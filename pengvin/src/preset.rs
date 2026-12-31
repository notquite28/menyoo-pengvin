use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use pengvin_kit::pengvin_mod::vehicles::{VEHICLES, Vehicle, VehicleCategory, vehicle_by_model};
use serde::Deserialize;

pub struct Entry {
    pub label: String,
    pub vehicle: &'static Vehicle,
}

#[derive(Deserialize)]
struct SavedVehicle {
    name: String,
    #[serde(default)]
    model_name: String,
    hash64: String,
}

pub fn is_road_vehicle(vehicle: &Vehicle) -> bool {
    !vehicle.is_aircraft()
        && !vehicle.is_boat()
        && vehicle.category != VehicleCategory::TrailersTrains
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
    .filter(|vehicle| is_road_vehicle(vehicle))
    .ok_or("unknown, mismatched, or non-road vehicle model")?;
    let name = saved.name.trim();
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err("invalid preset name".into());
    }
    Ok(Entry {
        label: format!("{name} [{}; model only]", vehicle.name),
        vehicle,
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
        assert_eq!(item.label, "My Banshee [Bravado Banshee; model only]");
        let item = parse(br#"{"name":"Old preset","hash64":"0x4892be1f9e76de37"}"#).unwrap();
        assert_eq!(item.vehicle.model, "banshee");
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
