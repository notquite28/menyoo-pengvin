use pengvin_kit::pengvin_mod::hooks::{Memory, Natives};
use pengvin_kit::prelude::{Host, Player, Vec3};

const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const PROTAG_MANAGER: usize = 0x0020_3E00;
const ACTIVATE_INTERACTIONS: usize = 0x01CA_3460;
const REFRESH_INTERACTIONS: usize = 0x0333_6160;
const INTERACTION_MANAGER: usize = 0x092E_0468;

fn read<const N: usize>(memory: Memory, address: usize) -> Option<[u8; N]> {
    let mut out = [0; N];
    memory.read(address, &mut out).then_some(out)
}

fn ptr(memory: Memory, address: usize) -> Option<usize> {
    read(memory, address)
        .map(usize::from_le_bytes)
        .filter(|&p| p > 0x10000)
}

fn u32_at(memory: Memory, address: usize) -> Option<u32> {
    read(memory, address).map(u32::from_le_bytes)
}

fn restore_greetings(host: Host) -> Result<(), &'static str> {
    let base = host.title_base();
    let len = host.title_image_size() as usize;
    if base == 0 || host.title_timestamp() != TITLE_TIMESTAMP || len < INTERACTION_MANAGER + 8 {
        return Err("Greeting recovery is unavailable on this title build");
    }
    let memory = host.memory();
    let call = |address, args: &[u64]| {
        // SAFETY: caller uses Menyoo's 1.0.2.1 integer/pointer bindings on the script tick.
        unsafe { memory.call_win64(address, args) }
            .map_err(|_| "The game refused to restore greeting prompts")
    };
    let manager = call(base + PROTAG_MANAGER, &[])? as usize;
    if let Some(id) = (manager > 0x10000)
        .then(|| u32_at(memory, manager + 0x68))
        .flatten()
        .filter(|&id| id != 0)
    {
        call(base + ACTIVATE_INTERACTIONS, &[id.into()])?;
        call(base + REFRESH_INTERACTIONS, &[])?;
    }
    if let Some(manager) = ptr(memory, base + INTERACTION_MANAGER)
        && let Some(count) = u32_at(memory, manager + 0x3C)
        && let Some(entries) = ptr(memory, manager + 0x40)
    {
        for i in 0..count.min(256) as usize {
            let Some(entry) = ptr(memory, entries + i * 8) else {
                continue;
            };
            let Some(flags) = u32_at(memory, entry + 0x10) else {
                continue;
            };
            if flags & (1 << 29) != 0 || flags & 0x10 == 0 {
                continue;
            }
            // SAFETY: this is the live manager entry's ForceDisabled flag; keep all other bits.
            if !unsafe { memory.write(entry + 0x10, &(flags & !0x10).to_le_bytes()) } {
                return Err("The game refused to reset a greeting prompt");
            }
            if let Some(object) = ptr(memory, entry + 8)
                && let Some(vtable) = ptr(memory, object)
                && let Some(notify) = ptr(memory, vtable + 0x128)
                && notify.checked_sub(base).is_some_and(|rva| rva < len)
            {
                call(notify, &[object as u64])?;
            }
        }
    }
    Ok(())
}

fn clear_npc_flags(host: Host, natives: Natives, player: Player) {
    let Some(origin) = player.position() else {
        return;
    };
    #[repr(align(16))]
    struct Nearby([u64; 8]);
    let mut nearby = Nearby([0; 8]);
    let [a, b] = player.cells();
    // SAFETY: live player and aligned nearby-ped array result, with no ped-type filter.
    if !unsafe {
        natives.call_void(
            0x8173_B594_DC07_0A03,
            &[a, b, nearby.0.as_mut_ptr() as u64, u64::from(u32::MAX)],
        )
    } {
        return;
    }
    let memory = host.memory();
    let array = nearby.0[0] as usize;
    let Some(count) = (array > 0x10000)
        .then(|| read::<8>(memory, array + 0x10))
        .flatten()
        .map(u64::from_le_bytes)
        .filter(|&n| n <= 512)
    else {
        return;
    };
    let mut candidates = Vec::new();
    for index in 0..count as usize {
        let Some(cells) = read::<16>(memory, array + 0x28 + index * 16) else {
            break;
        };
        let c = u64::from_le_bytes(cells[..8].try_into().unwrap());
        let d = u64::from_le_bytes(cells[8..].try_into().unwrap());
        if c == 0 || [c, d] == [a, b] {
            continue;
        }
        // SAFETY: candidate handles come from the native ped result; never reset another player.
        let Some([xy, z]) = (unsafe {
            if natives.call::<1>(0x7393_4974_EDAC_B3CB, &[c, d]) != Some([0]) {
                continue;
            }
            natives.call::<2>(0x6C66_0BB2_5792_A0F9, &[c, d, 1])
        }) else {
            continue;
        };
        let position = Vec3::new(
            f32::from_bits(xy as u32),
            f32::from_bits((xy >> 32) as u32),
            f32::from_bits(z as u32),
        );
        let distance = origin.distance(position);
        if distance <= 95.0 {
            candidates.push((distance, [c, d]));
        }
    }
    candidates.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    for (_, [c, d]) in candidates.into_iter().take(32) {
        for flag in [113, 224, 69] {
            // SAFETY: a nearby non-player ped and the same flags Menyoo clears.
            let _ = unsafe { natives.call_void(0x40BE_3B9C_E6EC_01B3, &[c, d, flag, 0]) };
        }
    }
}

pub(crate) fn fix(host: Host, player: Player) -> Result<(), &'static str> {
    let greetings = restore_greetings(host);
    let natives = host.natives();
    let flags = crate::native_actions::fix_world_prompts(natives, player);
    clear_npc_flags(host, natives, player);
    if !flags {
        return Err("The game refused to clear the player interaction flags");
    }
    greetings
}
