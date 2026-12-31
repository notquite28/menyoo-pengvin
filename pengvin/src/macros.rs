use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::sync::Arc;

use pengvin_kit::Vec3;

use crate::gameplay::Action;

const MAX_STEPS: usize = 4096;
const MAX_DEPTH: usize = 8;
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone)]
pub enum Step {
    Notify(Arc<str>),
    Wait(u64),
    Action(Action),
}

pub struct Macro {
    pub name: String,
    pub steps: Arc<[Step]>,
}

pub struct Runner {
    steps: Arc<[Step]>,
    next: usize,
    delay: f64,
}

impl Runner {
    pub fn new(program: &Macro) -> Self {
        Self {
            steps: Arc::clone(&program.steps),
            next: 0,
            delay: 0.0,
        }
    }

    pub fn tick(&mut self, dt: f64) -> Poll<'_> {
        self.delay -= dt;
        if self.delay > 0.0 {
            return Poll::Waiting;
        }
        let Some(step) = self.steps.get(self.next) else {
            return Poll::Done;
        };
        self.next += 1;
        match step {
            Step::Wait(ms) => {
                self.delay = *ms as f64 / 1000.0;
                Poll::Waiting
            }
            Step::Notify(message) => Poll::Notify(message),
            Step::Action(action) => Poll::Action(*action),
        }
    }
}

pub enum Poll<'a> {
    Waiting,
    Notify(&'a str),
    Action(Action),
    Done,
}

fn parse(name: String, source: &str) -> Result<Macro, String> {
    let mut blocks: Vec<(usize, Vec<Step>)> = vec![(1, Vec::new())];
    for (line, original) in source.trim_start_matches('\u{feff}').lines().enumerate() {
        let trimmed = original.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        let (command, rest) = trimmed
            .split_once(char::is_whitespace)
            .unwrap_or((trimmed, ""));
        let command = command.to_ascii_lowercase();
        let rest = rest.trim();
        let args = rest
            .split('#')
            .next()
            .unwrap_or("")
            .split("//")
            .next()
            .unwrap_or("")
            .trim();
        let fail = |why| format!("line {}: {why}", line + 1);
        if command == "repeat" {
            let count: usize = args.parse().map_err(|_| fail("invalid repeat count"))?;
            if count == 0 {
                return Err(fail("repeat count must be at least 1"));
            }
            if count > 100 || blocks.len() >= MAX_DEPTH {
                return Err(fail("repeat limit exceeded"));
            }
            blocks.push((count, Vec::new()));
            continue;
        }
        if command == "end" {
            if blocks.len() == 1 || !args.is_empty() {
                return Err(fail("unmatched end"));
            }
            let (count, body) = blocks.pop().unwrap();
            let parent = &mut blocks.last_mut().unwrap().1;
            if parent.len() + count * body.len() > MAX_STEPS {
                return Err(fail("expanded script is too long"));
            }
            for _ in 0..count {
                parent.extend_from_slice(&body);
            }
            continue;
        }
        let step = match command.as_str() {
            "notify" if !rest.is_empty() => {
                let formatted;
                let message = match rest.split_once('|') {
                    Some((title, body)) => {
                        formatted = format!("{}: {}", title.trim(), body.trim());
                        formatted.as_str()
                    }
                    None => rest,
                };
                let end = message
                    .char_indices()
                    .nth(240)
                    .map_or(message.len(), |(i, _)| i);
                Step::Notify(Arc::from(&message[..end]))
            }
            "wait" | "sleep" => Step::Wait(
                args.parse::<u64>()
                    .map_err(|_| fail("invalid wait"))?
                    .clamp(10, 60_000),
            ),
            "set_time" => {
                let mut parts = args
                    .split(|c: char| c.is_whitespace() || c == ':')
                    .filter(|part| !part.is_empty());
                let hour = parts
                    .next()
                    .and_then(|part| part.parse::<i32>().ok())
                    .ok_or_else(|| fail("invalid clock hour"))?;
                let mut part = |error| {
                    parts
                        .next()
                        .map_or(Ok(0), |value| value.parse::<i32>().map_err(|_| fail(error)))
                };
                let minute = part("invalid minute")?;
                let second = part("invalid second")?;
                if parts.next().is_some() {
                    return Err(fail("too many clock arguments"));
                }
                Step::Action(Action::SetTime(
                    hour.clamp(0, 23) as u32,
                    minute.clamp(0, 59) as u32,
                    second.clamp(0, 59) as u32,
                ))
            }
            "set_time_scale" | "time_scale" => {
                let speed = args
                    .parse::<f32>()
                    .ok()
                    .filter(|speed| speed.is_finite())
                    .ok_or_else(|| fail("invalid time scale"))?;
                Step::Action(Action::SetTimeScale(speed.clamp(0.1, 1.0)))
            }
            "god_mode" | "never_wanted" => {
                let enabled = match args.to_ascii_lowercase().as_str() {
                    "on" | "true" | "1" | "yes" | "enable" | "enabled" => true,
                    "off" | "false" | "0" | "no" | "disable" | "disabled" => false,
                    _ => return Err(fail("expected on or off")),
                };
                Step::Action(if command == "god_mode" {
                    Action::GodMode(Some(enabled))
                } else {
                    Action::NeverWanted(Some(enabled))
                })
            }
            "teleport" | "tp" => {
                let mut parts = args
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .filter(|part| !part.is_empty());
                let mut coord = || {
                    parts
                        .next()
                        .and_then(|part| part.parse::<f32>().ok())
                        .filter(|v| v.is_finite() && v.abs() < 100_000.0)
                        .ok_or_else(|| fail("invalid coordinates"))
                };
                let to = Vec3::new(coord()?, coord()?, coord()?);
                if parts.next().is_some() {
                    return Err(fail("too many coordinates"));
                }
                Step::Action(Action::Travel(to))
            }
            _ => {
                return Err(format!(
                    "line {}: unsupported or invalid command '{command}'",
                    line + 1
                ));
            }
        };
        let body = &mut blocks.last_mut().unwrap().1;
        if body.len() >= MAX_STEPS {
            return Err(fail("script is too long"));
        }
        body.push(step);
    }
    if blocks.len() != 1 {
        return Err("unclosed repeat".into());
    }
    let steps = blocks.pop().unwrap().1;
    if steps.is_empty() {
        return Err("script has no steps".into());
    }
    Ok(Macro {
        name,
        steps: steps.into(),
    })
}

pub fn load(dir: &Path, mut warn: impl FnMut(String)) -> io::Result<Vec<Macro>> {
    fs::create_dir_all(dir)?;
    let mut programs = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_file()
            || path
                .extension()
                .is_none_or(|ext| !ext.eq_ignore_ascii_case("ms"))
        {
            continue;
        }
        let result = (|| {
            let mut text = String::new();
            File::open(&path)
                .and_then(|file| file.take(MAX_BYTES + 1).read_to_string(&mut text))
                .map_err(|err| err.to_string())?;
            if text.len() as u64 > MAX_BYTES {
                return Err("script exceeds 256 KiB".into());
            }
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|name| !name.chars().any(char::is_control))
                .ok_or("invalid script filename")?;
            parse(name.into(), &text)
        })();
        match result {
            Ok(program) => programs.push(program),
            Err(err) => warn(format!("{}: {err}", path.display())),
        }
    }
    programs.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(programs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_nested_macro_preserves_execution_order() {
        let script = parse(
            "Example".into(),
            "repeat 2\n notify Test | hi\n wait 300\nend\nset_time 18:30",
        )
        .unwrap();
        let mut runner = Runner::new(&script);
        assert!(matches!(runner.tick(0.0), Poll::Notify("Test: hi")));
        assert!(matches!(runner.tick(0.0), Poll::Waiting));
        assert!(matches!(runner.tick(0.15), Poll::Waiting));
        assert!(matches!(runner.tick(0.14), Poll::Waiting));
        assert!(matches!(runner.tick(0.02), Poll::Notify("Test: hi")));
        assert!(matches!(runner.tick(0.0), Poll::Waiting));
        assert!(matches!(
            runner.tick(0.31),
            Poll::Action(Action::SetTime(18, 30, 0))
        ));
        assert!(matches!(runner.tick(0.0), Poll::Done));
    }

    #[test]
    fn repeat_notification_limit_preserves_text_and_order() {
        let long = "é".repeat(241);
        let mut source =
            format!("repeat 64\nrepeat 32\nnotify {long}\nnotify Title | final\nend\nend");
        let program = parse("Limit".into(), &source).unwrap();
        let mut runner = Runner::new(&program);
        let truncated = "é".repeat(240);
        for _ in 0..2_048 {
            assert!(matches!(runner.tick(0.0), Poll::Notify(text) if text == truncated));
            assert!(matches!(runner.tick(0.0), Poll::Notify("Title: final")));
        }
        assert!(matches!(runner.tick(0.0), Poll::Done));

        source.push_str("\nnotify extra");
        let Err(error) = parse("Over limit".into(), &source) else {
            panic!("accepted a 4,097th step");
        };
        assert!(error.contains("script is too long"));
    }

    #[test]
    fn rejects_whole_script_when_any_step_cannot_run() {
        for source in [
            "set_time 18\ngive_item 1",
            "repeat 2\nnotify one",
            "notify first\nrepeat 0\nnotify skipped\nend",
            "repeat 100\nrepeat 100\nnotify one\nend\nend",
            "teleport 1 NaN 3",
        ] {
            assert!(parse("Invalid".into(), source).is_err());
        }
    }
}
