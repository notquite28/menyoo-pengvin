use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use pengvin_kit::Vec3;

const MAX_BYTES: u64 = 128 * 1024;
const MAX_LOCATIONS: usize = 512;

pub struct Location {
    pub name: String,
    pub pos: Vec3,
}

fn parse(input: &str) -> Vec<Location> {
    input
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|raw| {
            let line = raw.trim();
            if line.is_empty() || line.starts_with([';', '#', '[']) {
                return None;
            }
            let (name, coords) = line.split_once('=')?;
            let name = name.trim();
            if name.is_empty() || name.chars().any(char::is_control) {
                return None;
            }
            let mut parts = coords.split(',');
            let mut axis = || {
                parts
                    .next()?
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|x| x.is_finite() && x.abs() < 100_000.0)
            };
            let pos = Vec3::new(axis()?, axis()?, axis()?);
            if parts.next().is_some() {
                return None;
            }
            Some(Location {
                name: name.into(),
                pos,
            })
        })
        .take(MAX_LOCATIONS)
        .collect()
}

pub fn load(path: &Path) -> io::Result<Vec<Location>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut text = String::new();
    let len = file.take(MAX_BYTES + 1).read_to_string(&mut text)?;
    if len as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Favourites.ini exceeds 128 KiB",
        ));
    }
    Ok(parse(&text))
}

pub fn next_name(existing: &[Location]) -> io::Result<String> {
    if existing.len() >= MAX_LOCATIONS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "saved location limit reached",
        ));
    }
    Ok((1..=MAX_LOCATIONS)
        .map(|index| format!("Saved Location {index}"))
        .find(|name| !existing.iter().any(|location| location.name == *name))
        .expect("fewer names than available slots"))
}

pub fn append(path: &Path, name: String, pos: Vec3) -> io::Result<Location> {
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let len = file.metadata()?.len();
    let prefix = if len == 0 { "[favourites]\n" } else { "\n" };
    let row = format!(
        "{prefix}{name} = {:.2}, {:.2}, {:.2}\n",
        pos.x, pos.y, pos.z
    );
    if len + row.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Favourites.ini exceeds 128 KiB",
        ));
    }
    file.write_all(row.as_bytes())?;
    Ok(Location { name, pos })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_names_and_rejects_incomplete_or_nonfinite_coordinates() {
        let locations = parse(
            "\u{feff}; Old Menyoo file\n[favourites]\n Pier = 13.2, -8.54, 2\nBad = 4, NaN, 2\nMissing = 1, 2\nExtra = 1, nope, 2, 3\n[not-a-location]\n",
        );
        assert_eq!(locations.len(), 1);
        assert_eq!(locations[0].name, "Pier");
        assert_eq!(locations[0].pos, Vec3::new(13.2, -8.54, 2.0));
    }
}
