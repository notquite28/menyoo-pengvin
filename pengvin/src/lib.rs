mod camera;
mod gameplay;
mod locations;
mod macros;
mod native_actions;
mod preset;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gameplay::{Action, Trainer};
use pengvin_kit::pengvin_mod::vehicles::{VEHICLES, Vehicle as VehicleModel};
use pengvin_kit::prelude::*;
use preset::Entry;

const SPAWN: &str = "pengvin:spawn_vehicle";
const SPAWN_RESULT: &str = "pengvin:spawn_vehicle_result";
const SPAWN_TIMEOUT: Duration = Duration::from_secs(65);
const ROWS: usize = 8;
const PAD_OPEN: u32 = PAD_RIGHT_SHOULDER | PAD_DPAD_DOWN;
const PAD_PAGING: u32 = PAD_LEFT_SHOULDER | PAD_RIGHT_SHOULDER;
const THEMES: &[&str] = &["Modern", "Classic"];

#[derive(Clone, Copy, Default)]
enum Page {
    #[default]
    Main,
    Player,
    Vehicle,
    Spawner,
    Teleport,
    SavedLocations,
    World,
    Weapons,
    Scripts,
    Camera,
}

#[derive(Clone, Copy)]
enum Item {
    Page(Page),
    Action(Action),
}

#[derive(Clone, Copy)]
enum Request {
    Spawn(usize),
    Action(Action),
    RunScript(usize),
    StopScript,
    SaveLocation,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Main => "Main Menu",
            Self::Player => "Player",
            Self::Vehicle => "Vehicle",
            Self::Spawner => "Vehicle Spawner",
            Self::Teleport => "Teleport",
            Self::SavedLocations => "Saved Locations",
            Self::World => "World",
            Self::Weapons => "Weapons",
            Self::Scripts => "Scripts & Macros",
            Self::Camera => "Camera",
        }
    }

    fn rows(self) -> &'static [(&'static str, Item)] {
        use Action::*;
        use Item::{Action as Do, Page as Open};
        match self {
            Self::Main => &[
                ("Player", Open(Self::Player)),
                ("Vehicle", Open(Self::Vehicle)),
                ("Teleport", Open(Self::Teleport)),
                ("World", Open(Self::World)),
                ("Weapons", Open(Self::Weapons)),
                ("Scripts & Macros", Open(Self::Scripts)),
                ("Camera", Open(Self::Camera)),
            ],
            Self::Player => &[
                ("Restore Health", Do(Heal)),
                ("Clear Wanted Level", Do(ClearWanted)),
                ("Toggle God Mode", Do(GodMode(None))),
                ("Toggle Never Wanted", Do(NeverWanted(None))),
            ],
            Self::Vehicle => &[
                ("Vehicle Spawner", Open(Self::Spawner)),
                ("Repair Vehicle", Do(Repair)),
                ("Clean Vehicle", Do(Clean)),
                ("Start Engine", Do(EngineOn)),
                ("Stop Engine", Do(EngineOff)),
                ("Remove Tracker", Do(RemoveTracker)),
            ],
            Self::Teleport => &[
                ("Teleport to Waypoint", Do(Waypoint)),
                ("Remember Current Location", Do(SaveLocation)),
                ("Return to Remembered Location", Do(ReturnToLocation)),
                ("Saved Locations", Open(Self::SavedLocations)),
            ],
            Self::World => &[
                ("Dawn", Do(SetTime(6, 0, 0))),
                ("Noon", Do(SetTime(12, 0, 0))),
                ("Dusk", Do(SetTime(18, 0, 0))),
                ("Midnight", Do(SetTime(0, 0, 0))),
                ("Clear Skies", Do(Weather("am_clear"))),
                ("Overcast", Do(Weather("am_overcast"))),
                ("Fog", Do(Weather("am_fog"))),
                ("Rain", Do(Weather("am_rain"))),
                ("Return Weather to Game", Do(ReleaseWeather)),
            ],
            Self::Weapons => &[
                ("Refill Current Weapon", Do(RefillAmmo)),
                ("Toggle Infinite Ammo", Do(InfiniteAmmo)),
                ("Toggle No Reload", Do(NoReload)),
            ],
            Self::Camera => &[("Toggle Detached Camera", Do(ToggleFreecam))],
            Self::Spawner | Self::Scripts | Self::SavedLocations => &[],
        }
    }
}

#[derive(Default)]
struct Menu {
    open: bool,
    page: Page,
    selected: usize,
    queued: Option<Request>,
    pending: Option<Instant>,
    status: String,
    pad_previous: u32,
    saved_locations: Vec<locations::Location>,
}

impl Menu {
    fn close(&mut self, host: Host) {
        self.open = false;
        self.queued = None;
        self.pad_previous = 0;
        let _ = host.input().focus(false);
    }

    fn visit(&mut self, page: Page) {
        self.page = page;
        self.selected = 0;
    }

    fn count(&self, vehicles: usize, scripts: usize) -> usize {
        match self.page {
            Page::Spawner => vehicles,
            Page::Scripts => scripts + 1,
            Page::SavedLocations => self.saved_locations.len() + 1,
            page => page.rows().len(),
        }
    }

    fn navigate(&mut self, key: u8, repeat: bool, count: usize) {
        match key {
            VK_ESCAPE if !repeat => self.open = false,
            VK_BACK if !repeat => match self.page {
                Page::Main => self.open = false,
                Page::Spawner => self.visit(Page::Vehicle),
                Page::SavedLocations => self.visit(Page::Teleport),
                _ => self.visit(Page::Main),
            },
            VK_UP => self.selected = self.selected.checked_sub(1).unwrap_or(count - 1),
            VK_DOWN => self.selected = (self.selected + 1) % count,
            VK_PRIOR => self.selected = self.selected.saturating_sub(ROWS),
            VK_NEXT => self.selected = (self.selected + ROWS).min(count - 1),
            VK_RETURN if !repeat && self.queued.is_none() => match self.page {
                Page::Spawner if self.pending.is_none() => {
                    self.queued = Some(Request::Spawn(self.selected));
                }
                Page::Spawner => {}
                Page::SavedLocations => {
                    self.queued = Some(match self.selected.checked_sub(1) {
                        Some(index) => {
                            Request::Action(Action::Travel(self.saved_locations[index].pos))
                        }
                        None => Request::SaveLocation,
                    });
                }
                Page::Scripts => {
                    self.queued = Some(match self.selected.checked_sub(1) {
                        Some(index) => Request::RunScript(index),
                        None => Request::StopScript,
                    });
                }
                page => match page.rows()[self.selected].1 {
                    Item::Page(page) => self.visit(page),
                    Item::Action(action) => self.queued = Some(Request::Action(action)),
                },
            },
            _ => {}
        }
    }

    fn report(&mut self, status: impl Into<String>) {
        self.pending = None;
        self.status = status.into();
    }

    fn spawn_result(&mut self, payload: &str) {
        if self.pending.is_none() {
            return;
        }
        let message = payload.trim();
        if message == "ok" {
            self.report("Host reported a vehicle spawn");
        } else if let Some(reason) = message.strip_prefix("err:") {
            self.report(format!("Spawn failed: {}", reason.trim()));
        }
    }
}

struct Menyoo {
    host: Host,
    entries: Vec<Entry>,
    menu: Arc<Mutex<Menu>>,
    trainer: Mutex<Trainer>,
    theme: Setting<usize>,
    passthrough: Setting<bool>,
    scripts: Vec<macros::Macro>,
    runner: Mutex<Option<macros::Runner>>,
}

impl Menyoo {
    fn dispatch(&self, vehicle: &VehicleModel, ready: bool) -> Result<(), &'static str> {
        let game = self.host.game();
        if !ready || game.is_faded_out() || game.is_switching_character() {
            return Err("Wait until story mode is ready");
        }
        let player = game.player().ok_or("Player unavailable")?;
        if player.is_dead() || !player.is_on_foot() || player.is_swimming() {
            return Err("Stand on foot on dry ground");
        }
        let from = player.position().ok_or("Player position unavailable")?;
        let heading = player
            .heading()
            .filter(|angle| angle.is_finite())
            .ok_or("Player heading unavailable")?;
        let (sin, cos) = heading.sin_cos();
        let x = from.x - sin * 6.0;
        let y = from.y + cos * 6.0;
        let z = game
            .ground_below(Vec3::new(x, y, from.z + 3.0))
            .filter(|ground| (ground - from.z).abs() <= 3.0)
            .ok_or("Face a clear stretch of ground")?;
        let order = format!("{} {x} {y} {} {heading}", vehicle.key, z + 0.3);
        self.host
            .events()
            .emit(SPAWN, &order, 0)
            .then_some(())
            .ok_or("Vehicle spawn service refused the request")
    }
}

impl NativeMod for Menyoo {
    const HAS_OVERLAY: bool = true;
    const HAS_KEY_LISTENER: bool = true;
    const HAS_GAMEPAD_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let dir = Path::new(host.data_dir()).join("Vehicles");
        let mut entries = std::fs::create_dir_all(&dir)
            .and_then(|()| preset::load(&dir, |err| host.log(LogLevel::Warn, &err)))
            .unwrap_or_else(|err| {
                host.log(LogLevel::Warn, &format!("{}: {err}", dir.display()));
                Vec::new()
            });
        entries.extend(
            VEHICLES
                .iter()
                .filter(|vehicle| preset::is_road_vehicle(vehicle))
                .map(|vehicle| Entry {
                    label: vehicle.name.into(),
                    vehicle,
                }),
        );
        let scripts_dir = Path::new(host.data_dir()).join("scripts");
        let scripts = macros::load(&scripts_dir, |why| host.log(LogLevel::Warn, &why))
            .unwrap_or_else(|why| {
                host.log(LogLevel::Warn, &format!("{}: {why}", scripts_dir.display()));
                Vec::new()
            });
        let path = Path::new(host.data_dir()).join("Favourites.ini");
        let saved_locations = locations::load(&path).unwrap_or_else(|why| {
            host.log(LogLevel::Warn, &format!("{}: {why}", path.display()));
            Vec::new()
        });
        let menu = Arc::new(Mutex::new(Menu {
            saved_locations,
            ..Menu::default()
        }));
        let toggle = Arc::clone(&menu);
        host.hotkey("menyoo-menu", "Toggle Menyoo")
            .key(VK_F7)
            .pad(PAD_OPEN)
            .on_press(move || {
                let mut menu = toggle.lock().unwrap();
                if menu.open {
                    menu.close(host);
                } else {
                    let input = host.input();
                    menu.open = input.window_focused() && input.focus(true);
                }
            })?;
        Ok(Self {
            host,
            entries,
            menu,
            trainer: Mutex::default(),
            theme: host.choice("theme", "Menu style", 0, THEMES).add()?,
            passthrough: host
                .toggle("passthrough", "Allow movement while Menyoo is open", false)
                .add()?,
            scripts,
            runner: Mutex::default(),
        })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let menu = Arc::clone(&self.menu);
        host.on_event(SPAWN_RESULT, move |payload| {
            menu.lock().unwrap().spawn_result(payload);
        })
    }

    fn tick(&self, _frame: u32, dt: f64, player_ready: bool) {
        let (request, menu_open) = {
            let mut menu = self.menu.lock().unwrap();
            if menu.open {
                let input = self.host.input();
                if !input.window_focused() {
                    menu.close(self.host);
                } else if !self.passthrough.get() {
                    input.block_title(BLOCK_KEYBOARD | BLOCK_MOUSE | BLOCK_ALL_PAD);
                }
            }
            if menu.pending.is_some_and(|at| at.elapsed() >= SPAWN_TIMEOUT) {
                menu.report("No spawn reply from PengVIn");
            }
            let request = menu.queued.take();
            if matches!(request, Some(Request::Spawn(_))) {
                menu.pending = Some(Instant::now());
                menu.status = "Waiting for PengVIn to spawn the vehicle...".into();
            }
            (request, menu.open)
        };
        if let Some(Request::Spawn(index)) = request {
            // The host may deliver a result synchronously. Do not hold the menu lock.
            if let Err(err) = self.dispatch(self.entries[index].vehicle, player_ready) {
                let mut menu = self.menu.lock().unwrap();
                if menu.pending.is_some() {
                    menu.report(err);
                }
            }
        }
        let mut runner = self.runner.lock().unwrap();
        match request {
            Some(Request::RunScript(index)) => {
                let program = &self.scripts[index];
                *runner = Some(macros::Runner::new(program));
                self.menu.lock().unwrap().status = format!("Running {}", program.name);
            }
            Some(Request::StopScript) => {
                self.menu.lock().unwrap().status = if runner.take().is_some() {
                    "Script stopped".into()
                } else {
                    "No script running".into()
                };
            }
            _ => {}
        }
        let mut trainer = self.trainer.lock().unwrap();
        if runner.is_none()
            && !trainer.active()
            && !matches!(request, Some(Request::Action(_) | Request::SaveLocation))
        {
            return;
        }
        let game = self.host.game();
        let ready = player_ready && !game.is_faded_out() && !game.is_switching_character();
        let player = ready
            .then(|| game.player())
            .flatten()
            .filter(|ped| !ped.is_dead());
        if ready && let Some(result) = trainer.confirm_tracker(self.host.natives(), dt) {
            self.menu.lock().unwrap().status = result.into();
        }
        if matches!(request, Some(Request::SaveLocation)) {
            let pos = player
                .filter(|player| player.is_on_foot() && !player.is_swimming())
                .and_then(|player| player.position());
            if let Some(pos) = pos {
                let name = locations::next_name(&self.menu.lock().unwrap().saved_locations);
                let path = Path::new(self.host.data_dir()).join("Favourites.ini");
                let saved = name.and_then(|name| locations::append(&path, name, pos));
                let mut menu = self.menu.lock().unwrap();
                menu.status = match saved {
                    Ok(saved) => {
                        let status = format!("Saved {}", saved.name);
                        menu.saved_locations.push(saved);
                        status
                    }
                    Err(err) => format!("Couldn't save location: {err}"),
                };
            } else {
                self.menu.lock().unwrap().status = "Stand on foot on dry ground".into();
            }
        } else if let Some(Request::Action(action)) = request {
            let result = player
                .ok_or("Wait until story mode is ready")
                .and_then(|player| trainer.run(self.host, game, player, action));
            self.menu.lock().unwrap().status = result.unwrap_or_else(|why| why).into();
        } else if let Some(player) = player
            && let Some(running) = runner.as_mut()
        {
            use macros::Poll;
            let end = match running.tick(dt) {
                Poll::Notify(message) => {
                    self.host.toast(message, 2500);
                    None
                }
                Poll::Action(action) => trainer
                    .run(self.host, game, player, action)
                    .err()
                    .map(|why| format!("Script stopped: {why}")),
                Poll::Waiting => None,
                Poll::Done => Some("Script completed".into()),
            };
            if let Some(status) = end {
                *runner = None;
                self.menu.lock().unwrap().status = status;
            }
        }
        trainer.update_camera(self.host, ready && player.is_some(), menu_open, dt);
        // Skip player writes while the title is loading or switching characters.
        if ready {
            trainer.maintain(player);
        }
    }

    fn on_key(&self, vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
        if !matches!(
            vk,
            VK_ESCAPE | VK_BACK | VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_RETURN
        ) {
            return false;
        }
        let mut menu = self.menu.lock().unwrap();
        if !menu.open || modifiers != 0 {
            return false;
        }
        if down {
            let count = menu.count(self.entries.len(), self.scripts.len());
            menu.navigate(vk, repeats != 0, count);
            if !menu.open {
                menu.close(self.host);
            }
        }
        true
    }

    fn on_gamepad(&self, slot: u32, connected: bool, pad: &mut Pad) -> u32 {
        if slot != 0 {
            return 0;
        }
        let mut menu = self.menu.lock().unwrap();
        if !connected {
            menu.pad_previous = 0;
            return 0;
        }
        let previous = std::mem::replace(&mut menu.pad_previous, pad.buttons);
        let pressed = pad.buttons & !previous;
        if !menu.open {
            return 0;
        }
        for (button, key) in [
            (PAD_B, VK_BACK),
            (PAD_A, VK_RETURN),
            (PAD_DPAD_UP, VK_UP),
            (PAD_DPAD_DOWN, VK_DOWN),
            (PAD_LEFT_SHOULDER, VK_PRIOR),
            (PAD_RIGHT_SHOULDER, VK_NEXT),
        ] {
            if pressed & button != 0 {
                let count = menu.count(self.entries.len(), self.scripts.len());
                menu.navigate(key, false, count);
                if !menu.open {
                    menu.close(self.host);
                }
                break;
            }
        }
        PAD_NAV_MASK | PAD_PAGING
    }

    fn overlay(&self, screen: &Overlay) {
        let menu = self.menu.lock().unwrap();
        if !menu.open {
            return;
        }
        let scale = (screen.width / 720.0).min(screen.height / 420.0).min(2.0);
        let (x, y, width) = (24.0 * scale, 24.0 * scale, 500.0 * scale);
        let first = (menu.selected / ROWS) * ROWS;
        let options = menu.page.rows();
        let count = menu.count(self.entries.len(), self.scripts.len());
        let end = (first + ROWS).min(count);
        let footer_y = y + (58.0 + 28.0 * (end - first) as f32) * scale;
        screen.rect(
            x,
            y,
            width,
            footer_y - y + 54.0 * scale,
            [0.04, 0.04, 0.06, 0.96],
            0.0,
        );
        let header = if self.theme.get() == 1 {
            [0.40, 0.05, 0.27, 1.0]
        } else {
            [0.16, 0.22, 0.45, 1.0]
        };
        screen.rect(x, y, width, 54.0 * scale, header, 0.0);
        screen.push_clip(x, y, width, footer_y - y + 54.0 * scale);
        let left = x + 12.0 * scale;
        let text =
            |y, label: &str, size, color| screen.text(left, y, label, size * scale, color, 0);
        text(y + 6.0 * scale, "MENYOO", 1.35, [1.0; 4]);
        text(
            y + 32.0 * scale,
            menu.page.title(),
            0.85,
            [0.85, 0.89, 1.0, 1.0],
        );
        for (row, index) in (first..end).enumerate() {
            let label = match menu.page {
                Page::Spawner => self.entries[index].label.as_str(),
                Page::Scripts if index == 0 => "Stop Running Script",
                Page::Scripts => self.scripts[index - 1].name.as_str(),
                Page::SavedLocations if index == 0 => "Save This Location",
                Page::SavedLocations => menu.saved_locations[index - 1].name.as_str(),
                _ => options[index].0,
            };
            let top = y + (58.0 + 28.0 * row as f32) * scale;
            let selected = index == menu.selected;
            if selected {
                screen.rect(x, top, width, 26.0 * scale, [0.89, 0.91, 0.96, 1.0], 0.0);
            }
            let color = if selected {
                [0.06, 0.08, 0.12, 1.0]
            } else {
                [1.0; 4]
            };
            text(top + 4.0 * scale, label, 0.95, color);
        }
        text(
            footer_y + 5.0 * scale,
            "Enter/A: Select  Backspace/B: Back  Esc: Close",
            0.8,
            [0.82, 0.84, 0.9, 1.0],
        );
        text(footer_y + 27.0 * scale, &menu.status, 0.8, [1.0; 4]);
        screen.pop_clip();
    }

    fn shutdown(&self) {
        let mut menu = self.menu.lock().unwrap();
        if menu.open {
            menu.close(self.host);
        }
    }
}

declare_mod!(Menyoo);

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_test::Title;

    struct MenyooWithMacro(Menyoo);

    impl NativeMod for MenyooWithMacro {
        const HAS_OVERLAY: bool = true;
        const HAS_KEY_LISTENER: bool = true;

        fn init(host: Host) -> Result<Self, String> {
            let scripts = Path::new(host.data_dir()).join("scripts");
            std::fs::create_dir_all(&scripts).unwrap();
            std::fs::write(
                scripts.join("Evening.ms"),
                "set_time 18:30\nwait 300\nset_time 23:15\n",
            )
            .unwrap();
            std::fs::write(
                Path::new(host.data_dir()).join("Favourites.ini"),
                "[favourites]\nOld Pier = 12, 34, 9",
            )
            .unwrap();
            Menyoo::init(host).map(Self)
        }

        fn tick(&self, frame: u32, dt: f64, ready: bool) {
            self.0.tick(frame, dt, ready);
        }

        fn on_key(&self, vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
            self.0.on_key(vk, down, repeats, modifiers)
        }

        fn overlay(&self, screen: &Overlay) {
            self.0.overlay(screen);
        }
    }

    #[test]
    fn installed_macro_starts_from_menu_and_stop_cancels_the_rest() {
        let title = Title::start::<MenyooWithMacro>();
        for vk in [VK_F7, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(title.world().clock, [18, 30, 0]);
        title.wait(150);
        assert_eq!(title.world().clock, [18, 30, 0]);
        title.press(VK_UP);
        title.press(VK_RETURN);
        title.wait(450);
        assert_eq!(title.world().clock, [18, 30, 0]);
        assert!(title.draw().texts().contains(&"Script stopped"));
    }

    #[test]
    fn windows_favorites_teleport_and_new_saves_preserve_the_original_file() {
        let title = Title::start::<MenyooWithMacro>();
        title.world().ground = Some(10.0);
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(title.world().player.position, [12.0, 34.0, 10.5]);
        title.press(VK_UP);
        title.press(VK_RETURN);
        let host = title.host();
        let path = Path::new(host.data_dir()).join("Favourites.ini");
        let stored = std::fs::read_to_string(&path).unwrap();
        assert!(stored.starts_with("[favourites]\nOld Pier = 12, 34, 9\n"));
        let places = locations::load(&path).unwrap();
        assert_eq!(places[1].name, "Saved Location 1");
        assert_eq!(places[1].pos, Vec3::new(12.0, 34.0, 10.5));
    }

    fn open_spawner(title: &Title) {
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
    }

    #[test]
    fn selected_vehicle_spawns_ahead_without_duplicate_requests() {
        let title = Title::start::<Menyoo>();
        title.world().player.position = [100.0, 200.0, 11.0];
        title.world().ground = Some(10.0);
        open_spawner(&title);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        title.press(VK_RETURN);
        assert_eq!(
            title.take_sent(),
            [(SPAWN.into(), format!("{} 100 206 10.3 0", VEHICLES[1].key))],
        );
    }

    #[test]
    fn host_failure_clears_pending_and_preserves_the_error() {
        // The SDK harness rejects raw, non-JSON replies sent by the real host.
        let mut menu = Menu {
            pending: Some(Instant::now()),
            ..Menu::default()
        };
        menu.spawn_result("err: model failed to load");
        menu.spawn_result("ok");
        assert_eq!(menu.status, "Spawn failed: model failed to load");
        assert!(menu.pending.is_none());
    }

    #[test]
    fn loading_and_missing_ground_never_enqueue_a_vehicle() {
        let title = Title::start::<Menyoo>();
        open_spawner(&title);
        title.world().loaded = false;
        title.press(VK_RETURN);
        assert!(title.take_sent().is_empty());
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Wait until story mode is ready")
        );
        title.world().loaded = true;
        title.world().ground = None;
        title.press(VK_RETURN);
        assert!(title.take_sent().is_empty());
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Face a clear stretch of ground")
        );
        title.press(VK_ESCAPE);
        assert!(title.draw().texts().is_empty());
    }

    #[test]
    fn overlay_fits_an_ordinary_and_a_small_window() {
        let title = Title::start::<Menyoo>();
        open_spawner(&title);
        title.press(VK_NEXT);
        for (width, height) in [(1920, 1080), (640, 360)] {
            let draw = title.draw_at(width, height);
            assert!(draw.texts().contains(&VEHICLES[ROWS].name));
            assert!(draw.outside().is_empty());
        }
    }

    #[test]
    fn controller_opens_menu_and_player_actions_change_the_title() {
        let title = Title::start::<Menyoo>();
        title.world().player.health = 31;
        title.world().player.wanted_level = 3;
        assert_eq!(title.press_pad(PAD_OPEN), PAD_OPEN);
        assert_eq!(title.press_pad(PAD_A), PAD_A);
        title.press_pad(PAD_A);
        assert_eq!(title.world().player.health, 200);
        title.press_pad(PAD_DPAD_DOWN);
        title.press_pad(PAD_A);
        assert_eq!(title.world().player.wanted_level, 0);
        title.press_pad(PAD_DPAD_DOWN);
        title.press_pad(PAD_A);
        assert!(title.world().player.invincible);
        title.press_pad(PAD_A);
        assert!(!title.world().player.invincible);
    }

    #[test]
    fn waypoint_uses_ground_height_not_the_waypoint_height() {
        let title = Title::start::<Menyoo>();
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Set a waypoint first"));
        title.world().waypoint = Some([12.0, 34.0, -99.0]);
        title.world().ground = Some(19.0);
        title.press(VK_RETURN);
        assert_eq!(title.world().player.position, [12.0, 34.0, 19.5]);
        title.world().waypoint = Some([3000.0, 4000.0, 0.0]);
        title.world().ground = None;
        title.press(VK_RETURN);
        assert_eq!(title.world().player.position, [12.0, 34.0, 19.5]);
    }

    #[test]
    fn vehicle_tools_repair_and_clean_the_current_car() {
        let title = Title::start::<Menyoo>();
        title.world().vehicle = Some(pengvin_test::Vehicle {
            engine_health: 0.25,
            body_health: 0.5,
            tank_health: 0.75,
            dirt: 12.0,
            ..Default::default()
        });
        for vk in [
            VK_F7, VK_DOWN, VK_RETURN, VK_DOWN, VK_RETURN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        let world = title.world();
        let car = world.vehicle.as_ref().unwrap();
        assert_eq!(
            (
                car.engine_health,
                car.body_health,
                car.tank_health,
                car.dirt
            ),
            (1.0, 1.0, 1.0, 0.0)
        );
    }

    #[test]
    fn world_controls_set_time_then_release_owned_weather() {
        let title = Title::start::<Menyoo>();
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_RETURN, VK_NEXT, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(title.world().clock, [6, 0, 0]);
        assert!(!title.world().weather_is_kept);
        title.press(VK_UP);
        title.press(VK_RETURN);
        assert!(title.world().weather_is("am_rain"));
        assert!(title.world().weather_is_kept);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(title.world().weather_is("am_clear"));
        assert!(!title.world().weather_is_kept);
    }

    #[test]
    fn menu_blocks_game_inputs_until_closed_or_passthrough_is_enabled() {
        let title = Title::start::<Menyoo>();
        title.press(VK_F7);
        assert!(title.press(VK_W));
        title.set("passthrough", true);
        assert!(!title.press(VK_W));
        assert!(title.press(VK_RETURN));
        title.set("passthrough", false);
        title.press(VK_ESCAPE);
        assert!(!title.press(VK_W));
    }

    #[test]
    fn tracker_removal_waits_for_the_actual_slot_to_clear() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        let slot = Arc::new(AtomicU64::new(0x3A40_2C7E));
        let read = Arc::clone(&slot);
        title.answer("0x5F92584040AFFA8B", move |_| [read.load(Relaxed)]);
        title.answer("0xBAF45734DD937C4E", |_| []);
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Tracker removal requested; checking")
        );
        let calls = title.calls("0xBAF45734DD937C4E");
        assert_eq!(calls.len(), 2);
        assert_eq!((calls[0][2], calls[1][2]), (0x3A40_2C7E, 0x8C57_0222));
        slot.store(0, Relaxed);
        title.wait(600);
        assert!(title.draw().texts().contains(&"Tracker slot is now empty"));
        title.press(VK_RETURN);
        assert_eq!(title.calls("0xBAF45734DD937C4E").len(), 2);
        slot.store(0x8C57_0222, Relaxed);
        title.press(VK_RETURN);
        assert_eq!(title.calls("0xBAF45734DD937C4E").len(), 2);
    }

    #[test]
    fn infinite_ammo_switches_the_live_state_in_both_directions() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let state = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&state);
        let write = Arc::clone(&state);
        title.answer("0xBA8D5AFA8221D032", move |_| [read.load(Relaxed)]);
        title.answer("0xB97496400434A90C", move |args| {
            write.store(args[2], Relaxed);
            []
        });
        for vk in [VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(state.load(Relaxed), 1);
        title.press(VK_RETURN);
        assert_eq!(state.load(Relaxed), 0);
    }

    #[test]
    fn detached_camera_moves_only_outside_menu_and_releases_its_handle() {
        let title = Title::start::<Menyoo>();
        title.answer("0xB7CB1BED799F158E", |_| [1]);
        title.answer("0xA7D6A859FDAD2D4A", |_| [0, 0]);
        title.answer("0x311391AF095691A5", |_| [70.0_f32.to_bits().into()]);
        title.answer("0xD81D29F467466460", |_| [42]);
        title.answer("0x1B6BD1B0CCD7EE98", |_| []);
        title.answer("0x3AC92C60BBEA0759", |_| [1]);
        title.answer("0x611B6219061182BE", |_| []);
        title.answer("0x2802AEBAB1981F49", |_| []);
        for vk in [VK_F7, VK_UP, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        title.hold(VK_W, 100);
        assert!(title.calls("0x611B6219061182BE").is_empty());
        title.press(VK_F7);
        title.hold(VK_W, 100);
        let movement = title.calls("0x611B6219061182BE");
        let first = &movement[0];
        assert_eq!(first[0], 42);
        assert!(f32::from_bits((first[1] >> 32) as u32) > -5.0);
        title.press(VK_F7);
        title.press(VK_RETURN);
        assert_eq!(title.calls("0x2802AEBAB1981F49"), [vec![42, 0]]);
        assert_eq!(title.calls("0x1B6BD1B0CCD7EE98").last().unwrap()[0], 0);
    }
}
