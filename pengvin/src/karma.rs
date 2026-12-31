use pengvin_kit::pengvin_mod::hooks::{Memory, Natives};
use pengvin_kit::prelude::Host;

// GTA VI 1.0.2.1 temperament natives and keys, verified by Kerosene/VISE.
const KEY_JASON: u32 = 0x257E_5BAC;
const KEY_LUCIA: u32 = 0x2FE5_AF54;
const GET_VALUE: u64 = 0xDBC5_FD94_E329_B1B7;
const SET_VALUE: u64 = 0x4FA3_A918_D3A6_2600;
const GET_LEVEL: u64 = 0x6FD0_83FF_CF8D_1155;
const GET_CONDITION: u64 = 0x8E7E_5529_D775_CC9F;
const SET_CONDITION: u64 = 0xB99B_A0E3_611E_FFBB;
pub const IRREDEEMABLE: i32 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    Jason,
    Lucia,
    Both,
}

impl Target {
    pub fn keys(self) -> &'static [u32] {
        match self {
            Self::Jason => &[KEY_JASON],
            Self::Lucia => &[KEY_LUCIA],
            Self::Both => &[KEY_JASON, KEY_LUCIA],
        }
    }
}
pub const TIERS: [(&str, f32); 4] = [
    ("Professional", 10.0),
    ("Hardened", -26.0),
    ("Violent", -56.0),
    ("Psycho", -85.0),
];

#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub key: u32,
    pub score: f32,
    pub level: i32,
    pub condition: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Lock {
    pub key: u32,
    pub score: f32,
    pub condition: i32,
}

pub fn read_key(natives: Natives, key: u32) -> Result<Profile, &'static str> {
    let [bits] = unsafe { natives.call::<1>(GET_VALUE, &[u64::from(key)]) }
        .ok_or("Karma score is unavailable")?;
    let score = f32::from_bits(bits as u32);
    if !score.is_finite() || !(-100.0..=10.0).contains(&score) {
        return Err("Karma score returned an invalid value");
    }
    let [level] = unsafe { natives.call::<1>(GET_LEVEL, &[u64::from(key)]) }
        .ok_or("Criminal profile level is unavailable")?;
    let [condition] = unsafe { natives.call::<1>(GET_CONDITION, &[u64::from(key)]) }
        .ok_or("Criminal profile condition is unavailable")?;
    Ok(Profile {
        key,
        score,
        level: level as i32,
        condition: condition as i32,
    })
}

pub fn read_target(natives: Natives, target: Target) -> Result<Vec<Profile>, &'static str> {
    target
        .keys()
        .iter()
        .map(|&key| read_key(natives, key))
        .collect()
}

pub fn describe_target(target: Target, profiles: &[Profile]) -> String {
    profiles
        .iter()
        .zip(target.keys())
        .map(|(profile, key)| format!("{}: {}", key_label(*key), describe(profile)))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn key_label(key: u32) -> &'static str {
    match key {
        KEY_JASON => "Jason",
        KEY_LUCIA => "Lucia",
        _ => "Protagonist",
    }
}

pub fn label(profile: &Profile) -> &'static str {
    if profile.condition == IRREDEEMABLE {
        return "Irredeemable";
    }
    match profile.level {
        7 => "Professional",
        5 => "Hardened",
        4 => "Violent",
        2 => "Psycho",
        _ => "Unknown",
    }
}

pub fn describe(profile: &Profile) -> String {
    format!(
        "{} | karma {:.1} | level {} | condition {}",
        label(profile),
        profile.score,
        profile.level,
        profile.condition
    )
}

pub fn apply(
    natives: Natives,
    key: u32,
    score: f32,
    condition: i32,
) -> Result<Profile, &'static str> {
    if !score.is_finite()
        || !(-100.0..=10.0).contains(&score)
        || !(0..=IRREDEEMABLE).contains(&condition)
    {
        return Err("Karma target is out of range");
    }
    // SAFETY: character key is one of the two verified story-character hashes and both
    // setters are stock script natives on the current script thread.
    let condition_ok =
        unsafe { natives.call_void(SET_CONDITION, &[u64::from(key), condition as u64]) };
    if !condition_ok {
        return Err("The game refused the criminal-profile condition");
    }
    let value_ok =
        unsafe { natives.call_void(SET_VALUE, &[u64::from(key), u64::from(score.to_bits())]) };
    if !value_ok {
        return Err("The game refused the criminal-profile score");
    }
    let after = read_key(natives, key)?;
    if after.condition != condition || (after.score - score).abs() > 0.6 {
        return Err("Criminal profile did not accept the change");
    }
    Ok(after)
}

pub fn set_tier_target(
    natives: Natives,
    target: Target,
    tier: i32,
) -> Result<Vec<Profile>, &'static str> {
    let tier = usize::try_from(tier).map_err(|_| "Unknown criminal-profile tier")?;
    let score = match TIERS.get(tier) {
        Some(&(_, score)) => Some(score),
        None if tier == TIERS.len() => None, // Irredeemable keeps the current score.
        None => return Err("Unknown criminal-profile tier"),
    };
    let mut profiles = Vec::with_capacity(target.keys().len());
    for &key in target.keys() {
        let profile = match score {
            Some(score) => apply(natives, key, score, 0)?,
            None => apply(natives, key, read_key(natives, key)?.score, IRREDEEMABLE)?,
        };
        profiles.push(profile);
    }
    Ok(profiles)
}

pub fn set_score_target(
    natives: Natives,
    target: Target,
    score: f32,
) -> Result<Vec<Profile>, &'static str> {
    let score = if score.is_finite() {
        score.clamp(-100.0, 10.0)
    } else {
        return Err("Karma target is out of range");
    };
    target
        .keys()
        .iter()
        .map(|&key| apply(natives, key, score, 0))
        .collect()
}

pub fn clear_target(natives: Natives, target: Target) -> Result<Vec<Profile>, &'static str> {
    target
        .keys()
        .iter()
        .map(|&key| apply(natives, key, 10.0, 0))
        .collect()
}

// The 1.0.2.1 stat prefixes differ from the temperament keys above. Shared-story
// counters apply to both protagonists; unaffiliated/unused slots are excluded.
const JASON_STAT_PREFIX: u32 = 0x2535_0E5C;
const LUCIA_STAT_PREFIX: u32 = 0xB363_4B85;
const SHARED_STAT_PREFIX: u32 = 0x5B5E_EFFE;
const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const STATS_INTERFACE: usize = 0x0A92_2F98;
const STAT_WRITE_GUARD: usize = 0x0856_87C0;
const STAT_WRITE_GUARD_2: usize = 0x0856_84E8;
const STAT_ID_IS_VALID: usize = 0x012D_0610;
const STAT_SYNC_SET_INT: usize = 0x05D5_1940;
const STAT_SYNC_SET_FLOAT: usize = 0x006F_E3D0;
const STAT_SYNC_SET_U32: usize = 0x0201_3860;
const STAT_SYNC_WRITE_RAW: usize = 0x0538_9480;
const STATS_UNAVAILABLE: &str = "Criminal history is unavailable until story stats are loaded";

// Installed Menyoo names.json entries in the Criminal category matched by the
// Windows reset: Crime Count, Busted, Heat Duration, Wanted Level, Negative Karma
// and Resist Arrest. Either the base or permutation can supply the catalog name.
const HISTORY_STATS: [u32; 10] = [
    0x1B53_D367, // Negative Karma Events
    0x433E_0E33, // Resist Arrest
    0x4771_A1EE, // Time In Wanted Level
    0x60D1_7E5D, // Evaded Wanted Level
    0x66D5_3921, // Lifetime Police Heat Duration
    0x8721_7F52, // Crime Count Lifetime
    0x91F9_A755, // Busted
    0xA34C_03A5, // Longest Time In Wanted Level
    0xECD8_759C, // Died Or Busted Wanted Level
    0xF0BE_0038, // Reached Wanted Level
];

#[repr(C)]
#[derive(Clone, Copy)]
struct StatId {
    base: u32,
    permutation: u32,
    prefix: u32,
}

const _: () = assert!(std::mem::size_of::<StatId>() == 12);

fn story_scope(prefix: u32) -> u8 {
    match prefix {
        JASON_STAT_PREFIX => 1,
        LUCIA_STAT_PREFIX => 2,
        SHARED_STAT_PREFIX => 3,
        _ => 0,
    }
}

fn target_scopes(target: Target) -> u8 {
    match target {
        Target::Jason => 1,
        Target::Lucia => 2,
        Target::Both => 3,
    }
}

// Each SwissTable group has sixteen control bytes and sixteen 24-byte entries.
const GROUP_SIZE: usize = 0x190;

fn history_entries(
    group: &[u8; GROUP_SIZE],
    scopes: u8,
) -> impl Iterator<Item = (StatId, usize)> + '_ {
    group[..16]
        .iter()
        .zip(group[16..].chunks_exact(24))
        .filter_map(move |(&control, slot)| {
            if control & 0x80 != 0 {
                return None;
            }
            let id = StatId {
                base: u32::from_le_bytes(slot[0..4].try_into().unwrap()),
                permutation: u32::from_le_bytes(slot[4..8].try_into().unwrap()),
                prefix: u32::from_le_bytes(slot[8..12].try_into().unwrap()),
            };
            if story_scope(id.prefix) & scopes == 0
                || !(HISTORY_STATS.contains(&id.base) || HISTORY_STATS.contains(&id.permutation))
            {
                return None;
            }
            let ptr = u64::from_le_bytes(slot[16..24].try_into().unwrap()) as usize;
            (ptr > 0x10000).then_some((id, ptr))
        })
}

fn with_write_guard<T>(
    memory: Memory,
    address: usize,
    write: impl FnOnce() -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    // SAFETY: the mapped guard is a byte, not a Rust bool.
    let flag = unsafe { memory.read_val::<u8>(address) }
        .ok_or("Could not read the story stat write guard")?;
    if flag != 0 {
        return write();
    }
    // SAFETY: lift only this known guard, then restore its previous byte after the synchronous call.
    if !unsafe { memory.write(address, &[1]) } {
        return Err("Could not enable story stat writes");
    }
    let result = write();
    if !unsafe { memory.write(address, &[flag]) } {
        return Err("Could not restore the story stat write guard");
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CounterWriter {
    Signed,
    Float,
    Bool,
    Unsigned,
    U64,
}

impl CounterWriter {
    fn for_type(base_type: u8) -> Self {
        match base_type {
            2 => Self::Float,
            4 => Self::Bool,
            5..=7 => Self::Unsigned,
            8 => Self::U64,
            _ => Self::Signed,
        }
    }

    fn zero(self, host: Host, iface: usize, id: &StatId) -> Result<(), &'static str> {
        let base = host.title_base();
        let memory = host.memory();
        let rejected = "The game refused to reset a criminal history counter";
        let invoke = |rva, args: &[u64]| {
            // SAFETY: validated build and verified integer Win64 arguments. The ID and
            // raw value buffers live until the synchronous setter returns.
            unsafe { memory.call_win64(base + rva, args) }
                .map(|result| result as u8)
                .map_err(|_| rejected)
        };
        let id_ptr = std::ptr::from_ref(id) as u64;
        if invoke(STAT_ID_IS_VALID, &[id_ptr])? == 0 {
            return Err("A criminal history counter is no longer valid");
        }

        // Menyoo tries write mode 4 only when the synchronous call in mode 1 returns false.
        let write = |mode| match self {
            Self::Signed => invoke(STAT_SYNC_SET_INT, &[iface as u64, id_ptr, 0, mode]),
            Self::Unsigned => invoke(STAT_SYNC_SET_U32, &[iface as u64, id_ptr, 0, mode]),
            Self::Bool => {
                let value = 0u8;
                invoke(
                    STAT_SYNC_WRITE_RAW,
                    &[iface as u64, id_ptr, (&raw const value) as u64, 1, mode],
                )
            }
            Self::U64 => {
                let value = 0u64;
                invoke(
                    STAT_SYNC_WRITE_RAW,
                    &[iface as u64, id_ptr, (&raw const value) as u64, 8, mode],
                )
            }
            Self::Float => {
                // The third Win64 argument is in XMM2, even when its value is zero.
                type SetFloat = unsafe extern "win64" fn(usize, *const StatId, f32, u64) -> u8;
                // SAFETY: the supported title build supplies this exact CStatsMgr signature.
                let setter: SetFloat = unsafe { std::mem::transmute(base + STAT_SYNC_SET_FLOAT) };
                host.memory_ext()
                    .run_guarded(|| unsafe { setter(iface, id, 0.0, mode) })
                    .map_err(|_| rejected)
            }
        };
        if write(1)? != 0 || write(4)? != 0 {
            Ok(())
        } else {
            Err(rejected)
        }
    }
}

pub(crate) fn reset_history(host: Host, target: Target) -> Result<usize, &'static str> {
    let base = host.title_base();
    let size = host.title_image_size() as usize;
    if base == 0 || host.title_timestamp() != TITLE_TIMESTAMP || size < STATS_INTERFACE + 8 {
        return Err("Criminal history reset is unavailable on this title build");
    }
    let memory = host.memory();
    // SAFETY: the stats global, map fields and vtable entries below are plain integers
    // and pointers, whose bytes are read through PengVIn's guarded memory API.
    let read_ptr = |addr| unsafe { memory.read_val::<usize>(addr) }.filter(|&ptr| ptr > 0x10000);
    let iface = read_ptr(base + STATS_INTERFACE).ok_or(STATS_UNAVAILABLE)?;
    let map = iface + 8;
    let groups = read_ptr(map + 0x18).ok_or(STATS_UNAVAILABLE)?;
    let group_count = unsafe { memory.read_val::<u32>(map + 0x10) }
        .filter(|count| (1..=0x10000).contains(count))
        .ok_or(STATS_UNAVAILABLE)?;
    if unsafe { memory.read_val::<u8>(map + 0x7D) } != Some(0) {
        return Err(STATS_UNAVAILABLE);
    }

    let scopes = target_scopes(target);
    let mut seen = 0;
    let mut targets = Vec::new();
    let mut group = [0; GROUP_SIZE];
    for index in 0..group_count as usize {
        if !memory.read(groups + index * GROUP_SIZE, &mut group) {
            return Err("Could not read the live criminal history table");
        }
        for (id, stat) in history_entries(&group, scopes) {
            let get_type = read_ptr(stat)
                .and_then(|vtable| read_ptr(vtable + 0xD8))
                .filter(|&addr| addr.wrapping_sub(base) < size)
                .ok_or("Could not identify a criminal history counter's type")?;
            // SAFETY: this is CStat::GetBaseType(CStat*) in the verified vtable.
            let base_type = unsafe { memory.call_win64(get_type, &[stat as u64]) }
                .map_err(|_| "Could not read a criminal history counter's type")?
                as u8;
            targets.push((id, CounterWriter::for_type(base_type)));
            seen |= story_scope(id.prefix) & scopes;
        }
    }
    if seen != scopes {
        return Err("Criminal history counters are unavailable for the selected protagonist(s)");
    }
    with_write_guard(memory, base + STAT_WRITE_GUARD, || {
        with_write_guard(memory, base + STAT_WRITE_GUARD_2, || {
            let mut first_error = None;
            for (id, writer) in &targets {
                if let Err(error) = writer.zero(host, iface, id) {
                    first_error.get_or_insert(error);
                }
            }
            match first_error {
                Some(error) => Err(error),
                None => Ok(targets.len()),
            }
        })
    })
}

pub fn lock(profile: Profile) -> Lock {
    Lock {
        key: profile.key,
        score: profile.score,
        condition: profile.condition,
    }
}

pub fn restore(natives: Natives, lock: Lock) -> Result<(), &'static str> {
    let current = read_key(natives, lock.key)?;
    if current.condition == lock.condition && (current.score - lock.score).abs() < 0.5 {
        return Ok(());
    }
    apply(natives, lock.key, lock.score, lock.condition).map(|_| ())
}

#[cfg(test)]
mod history_tests {
    use super::*;

    #[test]
    fn invalid_tiers_do_not_touch_either_protagonist() {
        let title = pengvin_test::Title::start_with(|_| Ok(()));
        let natives = title.host().natives();
        title.run(|| {
            for tier in [-1, i32::MIN, 5] {
                assert!(matches!(
                    set_tier_target(natives, Target::Both, tier),
                    Err("Unknown criminal-profile tier")
                ));
            }
        });
        assert!(title.calls("0xB99BA0E3611EFFBB").is_empty());
        assert!(title.calls("0x4FA3A918D3A62600").is_empty());
    }

    #[test]
    fn history_reset_selects_only_requested_live_protagonist_counters() {
        let mut group = [0x80; GROUP_SIZE];
        for (index, (control, base, permutation, prefix)) in [
            (0, 0x8721_7F52u32, 0u32, JASON_STAT_PREFIX),
            (0, 0x8721_7F52, 0, LUCIA_STAT_PREFIX),
            (0, 0x8721_7F52, 0, SHARED_STAT_PREFIX), // Shared story
            (0, 0x8721_7F52, 0, 0),                  // Unscoped
            (0, 0x29BF_0DEE, 0, JASON_STAT_PREFIX),  // Current level, not history
            (0xFE, 0x8721_7F52, 0, JASON_STAT_PREFIX), // Deleted slot
            (0, 0x29BF_0DEE, 0x1B53_D367, LUCIA_STAT_PREFIX), // Named permutation
        ]
        .into_iter()
        .enumerate()
        {
            group[index] = control;
            let slot = 16 + index * 24;
            group[slot..slot + 4].copy_from_slice(&base.to_le_bytes());
            group[slot + 4..slot + 8].copy_from_slice(&permutation.to_le_bytes());
            group[slot + 8..slot + 12].copy_from_slice(&prefix.to_le_bytes());
            group[slot + 16..slot + 24].copy_from_slice(&(0x10008u64 + index as u64).to_le_bytes());
        }

        let selected = |target| {
            history_entries(&group, target_scopes(target))
                .map(|(_, ptr)| ptr)
                .collect::<Vec<_>>()
        };
        assert_eq!(selected(Target::Jason), [0x10008, 0x1000A]);
        assert_eq!(selected(Target::Lucia), [0x10009, 0x1000A, 0x1000E]);
        assert_eq!(selected(Target::Both), [0x10008, 0x10009, 0x1000A, 0x1000E]);
    }

    #[test]
    fn counter_writer_maps_u64_to_raw_eight_byte_writes() {
        assert_eq!(CounterWriter::for_type(8), CounterWriter::U64);
        assert_eq!(CounterWriter::for_type(7), CounterWriter::Unsigned);
        assert_eq!(CounterWriter::for_type(1), CounterWriter::Signed);
    }
}
