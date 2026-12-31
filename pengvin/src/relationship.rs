use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::Host;

const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const RELATIONSHIP_OBJECT: usize = 0x0A94_B7A8;
const RELATIONSHIP_SET: u64 = 0xE511_D254_B392_363D;
const RELATIONSHIP_GRADE: u64 = 0x3F29_BC09_7139_E9E0;
const RELATIONSHIP_GET: u64 = 0x90E7_41FD_01D3_9097;

fn object(host: Host) -> Result<usize, &'static str> {
    if host.title_timestamp() != TITLE_TIMESTAMP || host.title_base() == 0 {
        return Err("Relationship controls are unavailable on this title build");
    }
    let address = host.title_base() + RELATIONSHIP_OBJECT;
    let mut bytes = [0u8; 8];
    if !host.memory().read(address, &mut bytes) {
        return Err("Relationship data is unavailable");
    }
    let object = usize::try_from(u64::from_le_bytes(bytes)).unwrap_or(0);
    if object <= 0x10000 {
        return Err("Relationship data is unavailable");
    }
    Ok(object)
}

fn read_i32(host: Host, address: usize) -> Option<i32> {
    let mut bytes = [0; 4];
    host.memory()
        .read(address, &mut bytes)
        .then(|| i32::from_le_bytes(bytes))
}

fn read_u8(host: Host, address: usize) -> Option<u8> {
    let mut byte = [0; 1];
    host.memory().read(address, &mut byte).then_some(byte[0])
}

fn write_i32(host: Host, address: usize, value: i32) -> bool {
    // SAFETY: the field belongs to the live relationship object read above.
    unsafe { host.memory().write(address, &value.to_le_bytes()) }
}

fn write_u8(host: Host, address: usize, value: u8) -> bool {
    // SAFETY: the field belongs to the live relationship object read above.
    unsafe { host.memory().write(address, &[value]) }
}

pub fn read(host: Host, natives: Natives) -> Result<i32, &'static str> {
    let _ = object(host)?;
    let [bits] = unsafe { natives.call::<1>(RELATIONSHIP_GET, &[]) }
        .ok_or("Relationship value unavailable")?;
    let value = f32::from_bits(bits as u32);
    if !value.is_finite() {
        return Err("Relationship value unavailable");
    }
    Ok(value.round().clamp(0.0, 100.0) as i32)
}

pub fn set(host: Host, natives: Natives, points: i32) -> Result<(), &'static str> {
    if !(0..=100).contains(&points) {
        return Err("Relationship points must be between 0 and 100");
    }
    let object = object(host)?;
    let high = read_i32(host, object + 0x188).ok_or("Relationship bounds unavailable")?;
    let low = read_i32(host, object + 0x18C).ok_or("Relationship bounds unavailable")?;
    let blocked = read_u8(host, object + 0x191).ok_or("Relationship state unavailable")?;
    let ok = write_i32(host, object + 0x188, high.max(points))
        && write_i32(host, object + 0x18C, low.min(points))
        && write_u8(host, object + 0x191, 0);
    let result = ok && unsafe { natives.call_void(RELATIONSHIP_SET, &[points as u64, 0]) };
    let _ = write_i32(host, object + 0x188, high);
    let _ = write_i32(host, object + 0x18C, low);
    let _ = write_u8(host, object + 0x191, blocked);
    if !result {
        return Err("The game refused the relationship update");
    }
    let grade = if points < 21 {
        0
    } else if points < 61 {
        1
    } else if points < 86 {
        2
    } else {
        3
    };
    let grade_ready = write_u8(host, object + 0x191, 0);
    let grade_ok = grade_ready && unsafe { natives.call_void(RELATIONSHIP_GRADE, &[grade]) };
    let _ = write_u8(host, object + 0x191, blocked);
    if !grade_ok {
        return Err("The game refused the relationship grade");
    }
    Ok(())
}
