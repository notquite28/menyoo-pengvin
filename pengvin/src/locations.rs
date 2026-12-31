use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Read, Write};
use std::path::Path;

use pengvin_kit::Vec3;

const MAX_BYTES: u64 = 128 * 1024;
const MAX_LOCATIONS: usize = 512;

#[derive(Clone)]
pub struct Location {
    pub name: String,
    pub pos: Vec3,
    row: Row,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Row {
    offset: usize,
    signature: u64,
}

fn rows(input: &str) -> impl Iterator<Item = (Row, &str)> {
    let mut offset = 0;
    let mut prefix = DefaultHasher::new();
    input.split_inclusive('\n').map(move |line| {
        // Include the preceding text to distinguish duplicates and detect stale selections.
        // Omit this row's line ending because appending can add an ending to the last row.
        let mut through_row = prefix.clone();
        through_row.write(line.trim_end_matches(['\r', '\n']).as_bytes());
        let row = Row {
            offset,
            signature: through_row.finish(),
        };
        prefix.write(line.as_bytes());
        offset += line.len();
        (row, line)
    })
}

fn valid_axis(value: f32) -> bool {
    value.abs() < 100_000.0
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with([';', '#', '['])
        && !name.contains('=')
        && !name.chars().any(char::is_control)
}

fn parse(input: &str) -> Vec<Location> {
    rows(input)
        .filter_map(|(row, raw)| {
            let line = if row.offset == 0 {
                raw.trim_start_matches('\u{feff}')
            } else {
                raw
            };
            let (name, coords) = line.trim().split_once('=')?;
            let name = name.trim();
            if !valid_name(name) {
                return None;
            }
            let mut parts = coords.split(',');
            let mut axis = || {
                parts
                    .next()?
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|&x| valid_axis(x))
            };
            let pos = Vec3::new(axis()?, axis()?, axis()?);
            if parts.next().is_some() {
                return None;
            }
            Some(Location {
                name: name.into(),
                pos,
                row,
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
    Ok(parse(&read_text(file)?))
}

fn read_text(file: impl Read) -> io::Result<String> {
    let mut text = String::new();
    let len = file.take(MAX_BYTES + 1).read_to_string(&mut text)?;
    if len as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Favourites.ini exceeds 128 KiB",
        ));
    }
    Ok(text)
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
    let name = name.trim().to_owned();
    if !valid_name(&name) || ![pos.x, pos.y, pos.z].into_iter().all(valid_axis) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid saved location",
        ));
    }
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)?;
    let mut text = read_text(&mut file)?;
    let len = text.len();
    let eol = match text.split_once('\n') {
        Some((first, _)) if first.ends_with('\r') => "\r\n",
        _ => "\n",
    };
    if text.trim_start_matches('\u{feff}').is_empty() {
        text.push_str("[favourites]");
        text.push_str(eol);
    } else if !text.ends_with('\n') {
        text.push_str(eol);
    }
    writeln!(
        &mut text,
        "{name} = {:.2}, {:.2}, {:.2}{eol}",
        pos.x, pos.y, pos.z
    )
    .expect("formatting a String cannot fail");
    text.pop(); // The line ending above already matches the existing file.
    if text.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Favourites.ini exceeds 128 KiB",
        ));
    }
    let (row, _) = rows(&text).last().expect("a row was just added");
    file.write_all(&text.as_bytes()[len..])?;
    Ok(Location { name, pos, row })
}

pub(crate) fn delete(path: &Path, location: &Location) -> io::Result<()> {
    // Keep any symlink to a shared copy of the Windows file in place.
    let path = path.canonicalize()?;
    let file = File::open(&path)?;
    let permissions = file.metadata()?.permissions();
    let text = read_text(file)?;
    let Some((row, raw)) = rows(&text).find(|(row, _)| *row == location.row) else {
        return Err(io::Error::other(
            "Favourites.ini changed; reload saved locations before deleting",
        ));
    };
    let end = row.offset + raw.len();
    let start = if row.offset == 0 {
        raw.len() - raw.trim_start_matches('\u{feff}').len()
    } else {
        row.offset
    };

    let temporary = path.with_extension("ini.tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.set_permissions(permissions)?;
        file.write_all(&text.as_bytes()[..start])?;
        file.write_all(&text.as_bytes()[end..])?;
        file.sync_all()?;
        drop(file);
        if read_text(File::open(&path)?)? != text {
            return Err(io::Error::other(
                "Favourites.ini changed while deleting the location",
            ));
        }
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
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

    #[test]
    fn delete_removes_only_the_selected_duplicate_and_preserves_the_windows_file() {
        let title = pengvin_test::Title::start_with(|_| Ok(()));
        let path = title.data_dir().join("Favourites.ini");
        let prefix = "\u{feff}; Menyoo PC saved spots\r\n[favourites]\r\n";
        let first = "Pier = 1.00, 2.00, 3.00\r\n";
        let second = " Pier = 1, 2, 3\r\n";
        let suffix =
            "\r\n[custom]\r\n# leave all other lines alone\r\nnoise = invalid\r\nLast = 4, 5, 6";
        fs::write(&path, format!("{prefix}{first}{second}{suffix}")).unwrap();
        let locations = load(&path).unwrap();
        delete(&path, &locations[1]).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{prefix}{first}{suffix}")
        );
    }

    #[test]
    fn delete_refuses_to_use_a_stale_row_after_an_external_edit() {
        let title = pengvin_test::Title::start_with(|_| Ok(()));
        let path = title.data_dir().join("Favourites.ini");
        let original = "[favourites]\nDock = 1, 2, 3\nPier = 1, 2, 3\n";
        fs::write(&path, original).unwrap();
        let locations = load(&path).unwrap();
        let edited = original.replace("[favourites]", "[replacement]");
        fs::write(&path, &edited).unwrap();
        assert!(delete(&path, &locations[0]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    }

    #[test]
    fn append_keeps_crlf_and_existing_selections_deletable() {
        let title = pengvin_test::Title::start_with(|_| Ok(()));
        let path = title.data_dir().join("Favourites.ini");
        let header = "\u{feff}[favourites]\r\n";
        fs::write(&path, format!("{header}Dock = 1, 2, 3")).unwrap();
        let locations = load(&path).unwrap();
        append(&path, "Pier".into(), Vec3::new(7.0, 8.0, 9.0)).unwrap();
        delete(&path, &locations[0]).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{header}Pier = 7.00, 8.00, 9.00\r\n")
        );
    }

    #[test]
    fn append_trims_names_and_rejects_names_invalid_after_trimming() {
        let title = pengvin_test::Title::start_with(|_| Ok(()));
        let path = title.data_dir().join("Favourites.ini");
        let saved = append(&path, "  Pier  ".into(), Vec3::new(1.0, 2.0, 3.0)).unwrap();
        assert_eq!(saved.name, "Pier");
        assert_eq!(load(&path).unwrap()[0].name, "Pier");
        for name in ["   ", " [Home]", "Bad=Name"] {
            assert!(append(&path, name.into(), Vec3::new(4.0, 5.0, 6.0)).is_err());
        }
        assert_eq!(load(&path).unwrap().len(), 1);
    }

    #[test]
    fn delete_keeps_bom_when_the_only_row_has_no_header() {
        let title = pengvin_test::Title::start_with(|_| Ok(()));
        let path = title.data_dir().join("Favourites.ini");
        fs::write(&path, "\u{feff}Pier = 1, 2, 3").unwrap();
        let locations = load(&path).unwrap();
        delete(&path, &locations[0]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}");

        let saved = append(&path, "New Pier".into(), Vec3::new(7.0, 8.0, 9.0)).unwrap();
        delete(&path, &saved).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}[favourites]\n");
    }
}
