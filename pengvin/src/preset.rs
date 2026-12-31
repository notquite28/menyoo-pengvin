use std::borrow::Cow;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::pengvin_mod::vehicles::{VEHICLES, Vehicle, vehicle_by_model};
use serde::Deserialize;

pub struct Entry {
    pub label: Cow<'static, str>,
    pub vehicle: &'static Vehicle,
    pub options: VehicleOptions,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct VehicleOptions {
    dirt_level: Option<f32>,
    invincible: Option<bool>,
    bulletproof_tires: Option<bool>,
    pub disable_tracker: Option<bool>,
}

impl VehicleOptions {
    pub fn has_settings(self, road: bool) -> bool {
        self.dirt_level.is_some()
            || self.invincible.is_some()
            || (road && self.bulletproof_tires.is_some())
    }

    pub fn apply(self, natives: Natives, [a, b]: [u64; 2], road: bool) -> bool {
        // These 1.0.2.1 natives take the two live vehicle cells followed by a float or BOOL.
        let mut applied = true;
        if let Some(level) = self.dirt_level {
            let arg = u64::from(level.clamp(0.0, 1.0).to_bits());
            // SAFETY: the spawn path identified this live vehicle, and the dirt argument is normalized.
            applied &= unsafe { natives.call_void(0x116E_A2F5_8A73_CB9F, &[a, b, arg]) };
        }
        if let Some(invincible) = self.invincible {
            // SAFETY: live vehicle reference followed by a BOOL.
            applied &=
                unsafe { natives.call_void(0x3BD9_0347_5A3C_78C9, &[a, b, invincible.into()]) };
        }
        if road && let Some(bulletproof) = self.bulletproof_tires {
            applied &= set_tires(natives, [a, b], bulletproof);
        }
        applied
    }
}

pub fn set_tires(natives: Natives, [a, b]: [u64; 2], bulletproof: bool) -> bool {
    // SAFETY: callers supply a live road vehicle or the player's occupied vehicle, and a BOOL.
    unsafe { natives.call_void(0xCAEF_901A_142F_5B16, &[a, b, (!bulletproof).into()]) }
}

pub fn bulletproof_tires(natives: Natives, vehicle: [u64; 2]) -> Option<bool> {
    // SAFETY: the two cells identify the vehicle the player occupies.
    unsafe { natives.call::<1>(0x04A1_1805_2839_F2CC, &vehicle) }.map(|[bursts]| bursts as u8 == 0)
}

#[derive(Deserialize)]
struct SavedVehicle {
    name: String,
    #[serde(default)]
    model_name: String,
    hash64: String,
    #[serde(flatten)]
    options: VehicleOptions,
}

fn parse(bytes: &[u8]) -> Result<Entry, String> {
    let saved: SavedVehicle = serde_json::from_slice(bytes).map_err(|err| err.to_string())?;
    let hash = saved
        .hash64
        .strip_prefix("0x")
        .and_then(|value| u64::from_str_radix(value, 16).ok())
        .ok_or("invalid model hash")?;
    let vehicle = if saved.model_name.is_empty() {
        VEHICLES.iter().find(|vehicle| vehicle.key == hash)
    } else {
        vehicle_by_model(&saved.model_name).filter(|vehicle| vehicle.key == hash)
    }
    .ok_or("unknown or mismatched vehicle model")?;
    let name = saved.name.trim();
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err("invalid preset name".into());
    }
    Ok(Entry {
        label: Cow::Owned(format!("{name} [{}]", vehicle.name)),
        vehicle,
        options: saved.options,
    })
}

pub fn load(dir: &Path, mut warn: impl FnMut(String)) -> io::Result<Vec<Entry>> {
    const MAX_PRESET: u64 = 64 * 1024;
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        if path
            .extension()
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("json"))
            || !item.file_type()?.is_file()
        {
            continue;
        }
        let imported = (|| {
            let mut bytes = Vec::new();
            File::open(&path)
                .and_then(|file| file.take(MAX_PRESET + 1).read_to_end(&mut bytes))
                .map_err(|err| err.to_string())?;
            if bytes.len() as u64 > MAX_PRESET {
                return Err("preset exceeds 64 KiB".into());
            }
            parse(&bytes)
        })();
        match imported {
            Ok(entry) => entries.push(entry),
            Err(err) => warn(format!("{}: {err}", path.display())),
        }
    }
    entries.sort_unstable_by(|a, b| a.label.cmp(&b.label));
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn imports_upstream_model_name_and_full_width_hash() {
        let data = br#"{
            "name": "My Banshee", "hash64": "0x4892be1f9e76de37", "model_name": "banshee",
            "primary_rgb": [0, 0, 0], "mod_items": [], "has_custom_primary_rgb": true
        }"#;
        let item = parse(data).unwrap();
        assert_eq!(item.vehicle.model, "banshee");
        assert_eq!(item.label, "My Banshee [Bravado Banshee]");
        let item = parse(br#"{"name":"Old preset","hash64":"0x4892be1f9e76de37"}"#).unwrap();
        assert_eq!(item.vehicle.model, "banshee");
    }

    #[test]
    fn imports_presets_for_aircraft_boats_and_trailers() {
        use pengvin_kit::pengvin_mod::vehicles::vehicle_by_model;

        for model in ["buzzard", "dodo", "seashark", "traileradvert"] {
            let vehicle = vehicle_by_model(model).unwrap();
            let json = format!(
                r#"{{"name":"Custom","model_name":"{model}","hash64":"0x{:016x}"}}"#,
                vehicle.key
            );
            assert_eq!(parse(json.as_bytes()).unwrap().vehicle, vehicle);
        }
    }

    #[test]
    fn preserves_explicit_false_and_keeps_omitted_fields_unset() {
        let item = parse(br#"{"name":"Night run","hash64":"0x4892be1f9e76de37","dirt_level":0.7,"bulletproof_tires":true,"disable_tracker":false}"#).unwrap();
        assert_eq!(item.options.dirt_level, Some(0.7));
        assert_eq!(item.options.bulletproof_tires, Some(true));
        assert_eq!(item.options.disable_tracker, Some(false));
        assert_eq!(item.options.invincible, None);
    }

    #[test]
    fn applies_only_saved_fields_to_the_resolved_vehicle() {
        use pengvin_kit::prelude::Kit;
        use pengvin_test::{Title, VEHICLE, Vehicle};
        let title = Title::start_with(|_| Ok(()));
        title.world().vehicle = Some(Vehicle {
            dirt: 0.2,
            ..Vehicle::default()
        });
        let item = parse(br#"{"name":"Dirt test","hash64":"0x4892be1f9e76de37","dirt_level":0.75,"invincible":true}"#).unwrap();
        assert!(title.run(|| {
            let host = title.host();
            let vehicle = host.game().player().unwrap().vehicle().unwrap();
            item.options.apply(host.natives(), vehicle.cells(), true)
        }));
        let world = title.world();
        let car = world.vehicle.as_ref().unwrap();
        assert_eq!(car.dirt, 0.75);
        assert!(car.invincible);
        drop(world);
        assert_eq!(title.calls("0x116EA2F58A73CB9F")[0][..2], VEHICLE);
        assert!(title.calls("0xCAEF901A142F5B16").is_empty());
    }

    #[test]
    fn rejects_wrong_or_truncated_models_instead_of_spawning_a_different_car() {
        for data in [
            r#"{"name":"Wrong model","hash64":"0x4892be1f9e76de37","model_name":"elegy"}"#,
            r#"{"name":"Truncated hash","hash64":"0x9e76de37","model_name":"banshee"}"#,
            r#"{"name":"Broken", "hash64": "0x4892be1f9e76de37""#,
        ] {
            assert!(parse(data.as_bytes()).is_err(), "{data}");
        }
    }
}
