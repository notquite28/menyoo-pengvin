use pengvin_kit::prelude::{Host, Player, Vec3};

// Research: ViceHook's heat fields and Kerosene's police heat notes for 1.0.2.1.
// https://github.com/0x000NULL/vicehook/blob/main/src/heatfields.cpp
// https://kerosene.gg/research/player/heat/
const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const PLAYER_OBJECT: usize = 0x0526_E340;
const HEAT_COMPONENT: usize = 0x00C7_FF90;
const CLEAR_HEAT: usize = 0x02AE_D210;
// Menyoo DX12 v4.3.2's installed RVA table, matched to the 1.0.2.1 Scarlett image.
const CLEAR_GLOBAL_BOUNTY: usize = 0x02AF_50A0;
const CLEAR_GLOBAL_BOUNTY_CODE: &str = "41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 28 4C 8B 25 D1 61 EB 06 48 89 CE 88 54 24 27 41 8B 7C 24 0C 85 FF 74 29";
const PLAYER_OBJECT_CODE: &str = "56 48 83 EC 20 E8 ? ? ? ? 48 85 C0 74 1E 48 89 C6 48 8B 00 BA 59 16 82 94 48 89 F1 FF 50 08 84 C0 74 09 48 89 F0";
const HEAT_COMPONENT_CODE: &str = "B8 11 05 00 00 48 8D 15 ? ? ? ? C4 E2 78 F7 C1 4C 69 C0 38 02 00 00 41 8B 44 10 14 85 C0 74 2E 4C 01 C2 44 0F B6 42 6D 41 81 F8 FF 00 00 00";
const CLEAR_HEAT_CODE: &str = "48 83 EC 38 41 8B 81 D0 00 00 00 41 C7 81 D0 00 00 00 00 00 00 00 C6 44 24 28 00 89 44 24 20 E8 ? ? ? ? 90 48 83 C4 38 C3";
const GROUP_SIZE: u64 = 0x110;
const SLOT_MASK: u32 = 0x1FFFF;
const RECORD_TAG: u32 = 0x6B14_18B5;
const TIERS: [u32; 6] = [
    0xDCE6_E966,
    0xB846_A9F9,
    0x7989_9614,
    0x622E_EB4E,
    0x5D81_EFFB,
    0x9326_A70C,
];
const INCOMPATIBLE: &str = "Wipe Heat is unavailable on this title build";
const RECORD_UNAVAILABLE: &str = "Could not read the player's heat records";

#[derive(Clone, Copy, PartialEq, Eq)]
struct Record {
    key: u32,
    address: u64,
}

struct Reader<F>(F);

impl<F: Fn(u64, &mut [u8]) -> bool> Reader<F> {
    fn bytes<const N: usize>(&self, base: u64, offset: u64) -> Result<[u8; N], &'static str> {
        let mut out = [0; N];
        let addr = base
            .checked_add(offset)
            .filter(|_| base != 0)
            .ok_or(RECORD_UNAVAILABLE)?;
        (self.0)(addr, &mut out)
            .then_some(out)
            .ok_or(RECORD_UNAVAILABLE)
    }

    fn word(&self, base: u64, offset: u64) -> Result<u32, &'static str> {
        self.bytes(base, offset).map(u32::from_le_bytes)
    }

    fn pointer(&self, base: u64, offset: u64) -> Result<u64, &'static str> {
        self.bytes(base, offset).map(u64::from_le_bytes)
    }

    fn visit_map(
        &self,
        header: u64,
        mut visit: impl FnMut(u32, u64) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let count = self.word(header, 0)?;
        if count > 32 {
            return Err(RECORD_UNAVAILABLE);
        }
        if count == 0 {
            return Ok(());
        }
        let groups = self.pointer(header, 8)?;
        for index in 0..u64::from(count) {
            let start = index * GROUP_SIZE;
            let occupied = self.bytes::<16>(groups, start)?;
            for (index, control) in occupied.into_iter().enumerate() {
                if control & 0x80 != 0 {
                    continue;
                }
                let offset = start + 0x10 + index as u64 * 16;
                visit(
                    self.word(groups, offset)?,
                    self.pointer(groups, offset + 8)?,
                )?;
            }
        }
        Ok(())
    }

    fn active(&self, address: u64) -> Result<bool, &'static str> {
        Ok(self.word(address, 0xD4)? == RECORD_TAG
            && self.word(address, 4)? == 1
            && TIERS.contains(&self.word(address, 0xD0)?))
    }

    fn records(&self, component: u64, id: u32) -> Result<[Option<Record>; 16], &'static str> {
        let mut out = [None; 16];
        let mut count = 0;
        let outer = component.checked_add(0x58).ok_or(RECORD_UNAVAILABLE)?;
        self.visit_map(outer, |owner, inner| {
            if owner & SLOT_MASK != id & SLOT_MASK {
                return Ok(());
            }
            self.visit_map(inner, |key, list| {
                let size = self.word(list, 4)?;
                if size > 8 {
                    return Err(RECORD_UNAVAILABLE);
                }
                if size == 0 {
                    return Ok(());
                }
                let rows = self.pointer(list, 8)?;
                for index in 0..u64::from(size) {
                    let address = self.pointer(rows, index * 8)?;
                    if address != 0
                        && self.active(address)?
                        && !out[..count]
                            .iter()
                            .flatten()
                            .any(|record: &Record| record.address == address)
                    {
                        *out.get_mut(count).ok_or(RECORD_UNAVAILABLE)? =
                            Some(Record { key, address });
                        count += 1;
                    }
                }
                Ok(())
            })
        })?;
        Ok(out)
    }
}

/// Menyoo's additional one-shot cleanup. Keep paint and tracked ownership intact.
fn clean_crime_traces(host: Host, player: Player) {
    let natives = host.natives();
    let [a, b] = player.cells();
    // SAFETY: live ped reference, documented script config flag and BOOL.
    unsafe {
        let _ = natives.call_void(0x40BE_3B9C_E6EC_01B3, &[a, b, 5, 0]);
        let _ = natives.call_void(0x40BE_3B9C_E6EC_01B3, &[a, b, 97, 1]);
        // Clear blood using the native; do not rebuild the protagonist's drawable.
        let _ = natives.call_void(0x5A5B_A7E8_701D_D98A, &[a, b]);
    }
    if let Some(vehicle) = player.vehicle() {
        vehicle.set_dirt(0.0);
        let [c, d] = vehicle.cells();
        // SAFETY: live vehicle reference plus the documented unlocked state.
        let _ = unsafe { natives.call_void(0xF8A2_AA26_6908_7595, &[c, d, 1]) };
    }
    let Some(origin) = player.position() else {
        return;
    };
    #[repr(align(16))]
    struct Out([u64; 8]);
    let mut out = Out([0; 8]);
    // SAFETY: live ped, aligned output, and the documented -1 filter. The game writes
    // a managed-array pointer into the first cell; only guarded reads follow it.
    if !unsafe {
        natives.call_void(
            0x8173_B594_DC07_0A03,
            &[a, b, out.0.as_mut_ptr() as u64, u64::from(u32::MAX)],
        )
    } {
        return;
    }
    let memory = host.memory();
    let reader = Reader(|address, bytes: &mut [u8]| memory.read(address as usize, bytes));
    let array = out.0[0];
    let Ok(count) = reader.pointer(array, 0x10) else {
        return;
    };
    if count > 512 {
        return;
    }
    let mut stamped = 0;
    for index in 0..count {
        let Ok([c, d]) = (|| {
            let offset = 0x28 + index * 16;
            Ok::<_, &'static str>([
                reader.pointer(array, offset)?,
                reader.pointer(array, offset + 8)?,
            ])
        })() else {
            break;
        };
        if c == 0 || [c, d] == [a, b] {
            continue;
        }
        // SAFETY: these entity queries take 16-byte script references. Never change a player.
        unsafe {
            if !natives
                .call::<1>(0xD225_B15A_307E_896E, &[c, d])
                .is_some_and(|[ped]| ped as u8 != 0)
                || !natives
                    .call::<1>(0x7393_4974_EDAC_B3CB, &[c, d])
                    .is_some_and(|[player]| player as u8 == 0)
            {
                continue;
            }
            let Some([xy, z]) = natives.call::<2>(0x6C66_0BB2_5792_A0F9, &[c, d, 1]) else {
                continue;
            };
            let at = Vec3::new(
                f32::from_bits(xy as u32),
                f32::from_bits((xy >> 32) as u32),
                f32::from_bits(z as u32),
            );
            if at.distance(origin) <= 45.0 {
                let _ = natives.call_void(0x40BE_3B9C_E6EC_01B3, &[c, d, 113, 1]);
                stamped += 1;
                if stamped == 24 {
                    break;
                }
            }
        }
    }
}

fn require_supported_title(host: Host) -> Result<(), &'static str> {
    (host.title_timestamp() == TITLE_TIMESTAMP && host.natives().on_script_thread())
        .then_some(())
        .ok_or(INCOMPATIBLE)
}

pub fn wipe(host: Host, player: Player) -> Result<(), &'static str> {
    clear_pursuit_and_records(host, player)?;
    clean_crime_traces(host, player);
    Ok(())
}

fn clear_pursuit_and_records(host: Host, player: Player) -> Result<(), &'static str> {
    require_supported_title(host)?;
    let image_len = host.title_image_size() as usize;
    let memory = host.memory();
    let base = host.title_base();
    let checked_code = |rva: usize, fingerprint: &str| {
        let parts = fingerprint.split_ascii_whitespace();
        let len = parts.clone().count();
        let mut buffer = [0; 64];
        let bytes = buffer.get_mut(..len)?;
        let function = base
            .checked_add(rva)
            .filter(|_| base != 0 && rva + len <= image_len)?;
        if !memory.read(function, bytes) {
            return None;
        }
        parts
            .zip(bytes)
            .all(|(pattern, actual)| {
                pattern == "?" || u8::from_str_radix(pattern, 16).ok() == Some(*actual)
            })
            .then_some(function)
    };
    let resolve_player = checked_code(PLAYER_OBJECT, PLAYER_OBJECT_CODE).ok_or(INCOMPATIBLE)?;
    let get_component = checked_code(HEAT_COMPONENT, HEAT_COMPONENT_CODE).ok_or(INCOMPATIBLE)?;
    let clear = checked_code(CLEAR_HEAT, CLEAR_HEAT_CODE).ok_or(INCOMPATIBLE)?;
    let clear_bounty =
        checked_code(CLEAR_GLOBAL_BOUNTY, CLEAR_GLOBAL_BOUNTY_CODE).ok_or(INCOMPATIBLE)?;
    #[repr(align(16))]
    struct Reference([u64; 2]);
    let reference = Reference(player.cells());
    // SAFETY: build and function bytes checked above; the title receives one pointer to a
    // live, aligned 16-byte player reference on its script thread.
    let object = unsafe { memory.call_win64(resolve_player, &[reference.0.as_ptr() as u64]) }
        .map_err(|_| RECORD_UNAVAILABLE)?;
    let reader = Reader(|address, out: &mut [u8]| memory.read(address as usize, out));
    let id = reader.word(object, 0x9C)?;
    if id == 0 {
        return Err(RECORD_UNAVAILABLE);
    }

    // 1.0.2.1's SET_PLAYER_WANTED_LEVEL reaches the forced clear branch at level 0.
    // VISE's law audit traces the script wrapper into SetWantedLevel_Core at 0x02367480.
    if !crate::native_actions::set_wanted(host.natives(), player, 0) {
        return Err("The game refused the forced wanted reset");
    }
    // SAFETY: the exact title code and script thread were checked above. Windows
    // Menyoo calls this routine with region_hash = 0 and flag = 0 for the global wipe.
    unsafe { memory.call_win64(clear_bounty, &[0, 0]) }
        .map_err(|_| "Wanted reset requested; global bounty reset failed")?;

    // SAFETY: verified typed component getter takes the live player's u32 entity ID.
    let component = unsafe { memory.call_win64(get_component, &[u64::from(id)]) }
        .map_err(|_| RECORD_UNAVAILABLE)?;
    if component == 0 {
        return Err(RECORD_UNAVAILABLE);
    }
    let records = reader.records(component, id)?;
    let mut cleared = false;
    for record in records.into_iter().flatten() {
        if !reader.active(record.address)? {
            continue;
        }
        // SAFETY: verified engine routine accepts (owner, owner, key, record); the record was
        // found in that player's table and its tag, header and live tier were rechecked.
        unsafe {
            memory.call_win64(
                clear,
                &[object, object, u64::from(record.key), record.address],
            )
        }
        .map_err(|_| "The game could not wipe all heat records")?;
        cleared = true;
    }
    if !cleared {
        return Ok(());
    }
    // SAFETY: same verified getter and live player ID. Resolve again because the clear can
    // remove records and change the map rather than just updating the old entries.
    let after = unsafe { memory.call_win64(get_component, &[u64::from(id)]) }
        .map_err(|_| "Heat wipe could not be confirmed")?;
    if after == 0 {
        return Err("Heat wipe could not be confirmed");
    }
    let remaining = reader
        .records(after, id)
        .map_err(|_| "Heat wipe could not be confirmed")?;
    if remaining.iter().any(Option::is_some) {
        return Err("Heat remains after the wipe");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_heat_is_a_single_pass_and_new_crime_can_restore_stars() {
        use crate::Menyoo;
        use pengvin_kit::prelude::{VK_DOWN, VK_F7, VK_RETURN, VK_UP};
        use pengvin_test::{PLAYER, Title};
        use std::cell::Cell;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

        const BASE: usize = 0x1000_0000;
        const OBJECT: usize = 0x8000;
        const COMPONENT: usize = 0x9000;
        thread_local! {
            static HEAT_READABLE: Cell<bool> = const { Cell::new(false) };
            static BOUNTY_MATCHES: Cell<bool> = const { Cell::new(true) };
            static BOUNTY_REFUSES: Cell<bool> = const { Cell::new(false) };
            static BOUNTY_CALLS: Cell<usize> = const { Cell::new(0) };
        }

        unsafe extern "C" fn read(address: usize, out: *mut u8, len: usize) -> bool {
            // SAFETY: the fixture receives the SDK's writable buffer of length `len`.
            let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
            match address.checked_sub(BASE) {
                Some(PLAYER_OBJECT | HEAT_COMPONENT | CLEAR_HEAT | CLEAR_GLOBAL_BOUNTY) => {
                    let code = match address - BASE {
                        PLAYER_OBJECT => PLAYER_OBJECT_CODE,
                        HEAT_COMPONENT => HEAT_COMPONENT_CODE,
                        CLEAR_HEAT => CLEAR_HEAT_CODE,
                        _ => CLEAR_GLOBAL_BOUNTY_CODE,
                    };
                    let parts = code.split_ascii_whitespace();
                    if parts.clone().count() != len {
                        return false;
                    }
                    for (dst, part) in out.iter_mut().zip(parts) {
                        *dst = u8::from_str_radix(part, 16).unwrap_or(0);
                    }
                    if address == BASE + CLEAR_GLOBAL_BOUNTY && !BOUNTY_MATCHES.get() {
                        out[0] ^= 1;
                    }
                }
                _ if address == OBJECT + 0x9C && HEAT_READABLE.get() => {
                    out.copy_from_slice(&1u32.to_le_bytes());
                }
                _ if address == COMPONENT + 0x58 => out.copy_from_slice(&0u32.to_le_bytes()),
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
            let value = match address.checked_sub(BASE) {
                Some(PLAYER_OBJECT) => OBJECT,
                Some(HEAT_COMPONENT) => COMPONENT,
                Some(CLEAR_GLOBAL_BOUNTY) => {
                    // SAFETY: the host passes an array of `len` argument cells.
                    if unsafe { std::slice::from_raw_parts(args, len) } != [0, 0] {
                        return false;
                    }
                    BOUNTY_CALLS.set(BOUNTY_CALLS.get() + 1);
                    if BOUNTY_REFUSES.get() {
                        return false;
                    }
                    0
                }
                _ => return false,
            };
            // SAFETY: the SDK provides a writable result cell.
            unsafe { result.write(value as u64) };
            true
        }

        let title = Title::builder()
            .host(|host| {
                host.title_timestamp = TITLE_TIMESTAMP;
                host.title_base = BASE;
                host.title_image_size = (PLAYER_OBJECT + 64) as u32;
                host.memory.read = read;
                host.memory.call_win64 = call;
            })
            .start::<Menyoo>();
        const SET_WANTED: &str = "0x88C97E5E37D82C5F";
        const GET_WANTED: &str = "0xF6740262543ACD06";
        let [a, b] = PLAYER;
        let wanted = Arc::new(AtomicU64::new(3));
        let read = Arc::clone(&wanted);
        title.answer(GET_WANTED, move |_| [read.load(Relaxed)]);
        let set = Arc::clone(&wanted);
        title.answer(SET_WANTED, move |args| {
            assert_eq!(args, [a, b, 0]);
            set.store(args[2], Relaxed);
            []
        });
        title.answer("0x40BE3B9CE6EC01B3", |_| []);
        title.answer("0x5A5BA7E8701DD98A", |_| []);
        title.answer("0x8173B594DC070A03", |_| []);
        HEAT_READABLE.set(false);
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&RECORD_UNAVAILABLE));
        assert!(title.calls("0x5A5BA7E8701DD98A").is_empty());
        assert!(title.calls(SET_WANTED).is_empty());
        assert_eq!(BOUNTY_CALLS.get(), 0);

        HEAT_READABLE.set(true);
        BOUNTY_MATCHES.set(false);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&INCOMPATIBLE));
        assert_eq!(wanted.load(Relaxed), 3);
        assert!(title.calls(SET_WANTED).is_empty());
        assert_eq!(BOUNTY_CALLS.get(), 0);

        BOUNTY_MATCHES.set(true);
        BOUNTY_REFUSES.set(true);
        title.press(VK_RETURN);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Wanted reset requested; global bounty reset failed")
        );
        assert_eq!(BOUNTY_CALLS.get(), 1);
        assert!(title.calls("0x5A5BA7E8701DD98A").is_empty());

        BOUNTY_REFUSES.set(false);
        wanted.store(3, Relaxed);
        let before = BOUNTY_CALLS.get();
        title.press(VK_RETURN);
        assert_eq!(BOUNTY_CALLS.get(), before + 1);
        assert_eq!(wanted.load(Relaxed), 0);
        title.wait(300);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Pursuit, player heat and global bounty cleared")
        );
        assert_eq!(
            title.calls("0x40BE3B9CE6EC01B3"),
            [vec![a, b, 5, 0], vec![a, b, 97, 1]]
        );
        assert_eq!(title.calls("0x5A5BA7E8701DD98A"), [vec![a, b]]);

        wanted.store(2, Relaxed);
        title.frame();
        title.wait(400);
        assert_eq!(wanted.load(Relaxed), 2);
        assert_eq!(BOUNTY_CALLS.get(), before + 1);
        assert_eq!(title.calls(SET_WANTED), [vec![a, b, 0], vec![a, b, 0]]);
        assert!(title.calls("0x11DC91E6D75B42D3").is_empty());
        assert!(title.calls("0x3CDC5451252F7504").is_empty());
    }

    fn word(memory: &mut [u8], addr: usize, value: u32) {
        memory[addr..addr + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn pointer(memory: &mut [u8], addr: usize, value: u64) {
        memory[addr..addr + 8].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn heat_walk_clears_only_unique_live_records_for_the_player() {
        let mut bytes = [0; 2048];
        let component = 0x20;
        let owner_map = 0x100;
        let inner = 0x220;
        let heat_map = 0x300;
        let list = 0x450;
        let records = 0x480;
        let live = 0x500;
        let dead = 0x600;
        word(&mut bytes, component + 0x58, 1);
        pointer(&mut bytes, component + 0x60, owner_map as u64);
        bytes[owner_map..owner_map + 16].fill(0x80);
        bytes[owner_map] = 0x11;
        bytes[owner_map + 1] = 0x10;
        word(&mut bytes, owner_map + 0x10, 0x60002);
        pointer(&mut bytes, owner_map + 0x18, inner as u64);
        // This wrong-owner entry points outside readable memory and must never be traversed.
        word(&mut bytes, owner_map + 0x20, 0x60003);
        pointer(&mut bytes, owner_map + 0x28, 0xFFFF_0000);
        word(&mut bytes, inner, 1);
        pointer(&mut bytes, inner + 8, heat_map as u64);
        bytes[heat_map..heat_map + 16].fill(0x80);
        bytes[heat_map] = 0x08;
        word(&mut bytes, heat_map + 0x10, 42);
        pointer(&mut bytes, heat_map + 0x18, list as u64);
        word(&mut bytes, list + 4, 3);
        pointer(&mut bytes, list + 8, records as u64);
        pointer(&mut bytes, records, live as u64);
        pointer(&mut bytes, records + 8, live as u64);
        pointer(&mut bytes, records + 16, dead as u64);
        word(&mut bytes, live + 4, 1);
        word(&mut bytes, live + 0xD0, TIERS[2]);
        word(&mut bytes, live + 0xD4, RECORD_TAG);
        let reader = Reader(|addr, target: &mut [u8]| {
            let Some(source) = bytes.get(addr as usize..addr as usize + target.len()) else {
                return false;
            };
            target.copy_from_slice(source);
            true
        });
        let found = reader.records(component as u64, 2).unwrap();
        assert!(
            found[0]
                == Some(Record {
                    key: 42,
                    address: live as u64
                })
        );
        assert!(found[1..].iter().all(Option::is_none));
    }
}
