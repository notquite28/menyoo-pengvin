use pengvin_kit::pengvin_mod::hooks::Natives;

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
    let mut profiles = Vec::with_capacity(target.keys().len());
    for &key in target.keys() {
        if tier == 4 {
            let current = read_key(natives, key)?;
            profiles.push(apply(natives, key, current.score, IRREDEEMABLE)?);
        } else {
            let (_, score) = TIERS
                .get(tier.max(0) as usize)
                .copied()
                .ok_or("Unknown criminal-profile tier")?;
            profiles.push(apply(natives, key, score, 0)?);
        }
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
