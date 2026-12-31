mod cash;
mod gameplay;
mod heat;
mod karma;
mod locations;
mod macros;
mod native_actions;
mod preset;
mod pursuit;
mod relationship;
mod spawn_seat;
mod stock_stats;
mod travel;
mod waypoints;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gameplay::{Action, ActionSource, Trainer};
use pengvin_kit::pengvin_mod::vehicles::VEHICLES;
use pengvin_kit::prelude::*;
use preset::Entry;

const SPAWN: &str = "pengvin:spawn_vehicle";
const SPAWN_RESULT: &str = "pengvin:spawn_vehicle_result";
const SPAWN_TIMEOUT: Duration = Duration::from_secs(65);
const ROWS: usize = 8;
const PAD_OPEN: u32 = PAD_RIGHT_SHOULDER | PAD_DPAD_DOWN;
const PAD_PAGING: u32 = PAD_LEFT_SHOULDER | PAD_RIGHT_SHOULDER;
const THEMES: &[&str] = &["Modern", "Classic"];

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Page {
    #[default]
    Main,
    Player,
    Health,
    Movement,
    BodyStats,
    Cash,
    Relationship,
    CriminalProfile,
    Wanted,
    Vehicle,
    Spawner,
    Teleport,
    SavedLocations,
    WaypointManager,
    WaypointPresets,
    SavedWaypoints,
    World,
    WeatherPresets,
    Weapons,
    Scripts,
}

#[derive(Clone, Copy)]
enum Item {
    Page(Page),
    Action(Action),
    SaveWaypoint,
}

#[derive(Clone, Copy)]
enum Request {
    Spawn(usize),
    Action(Action),
    RunScript(usize),
    StopScript,
    SaveLocation,
    SaveWaypoint,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Main => "Main Menu",
            Self::Player => "Player",
            Self::Health => "Health & Recovery",
            Self::Movement => "Movement & Physics",
            Self::BodyStats => "Body & Stats",
            Self::Cash => "Cash & BuckMe",
            Self::Relationship => "Relationship & Karma",
            Self::CriminalProfile => "Criminal Record & Karma",
            Self::Wanted => "Set Wanted Level",
            Self::Vehicle => "Vehicle",
            Self::Spawner => "Vehicle Spawner",
            Self::Teleport => "Teleport",
            Self::SavedLocations => "Saved Locations",
            Self::WaypointManager => "Waypoint Manager",
            Self::WaypointPresets => "Menyoo Landmarks",
            Self::SavedWaypoints => "Saved Waypoints",
            Self::World => "World",
            Self::WeatherPresets => "All Weather Presets",
            Self::Weapons => "Weapons",
            Self::Scripts => "Scripts & Macros",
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
            ],
            Self::Player => &[
                ("Heal & Refill", Do(Heal)),
                ("Clear Wanted Level", Do(ClearWanted)),
                ("Toggle God Mode", Do(GodMode(None))),
                ("Toggle Never Wanted", Do(NeverWanted(None))),
                ("Health & Recovery", Open(Self::Health)),
                ("Movement & Physics", Open(Self::Movement)),
                ("Set Wanted Level", Open(Self::Wanted)),
                ("Toggle Invisibility", Do(Invisibility)),
                ("Wipe Heat", Do(WipeHeat)),
                ("Body & Stats", Open(Self::BodyStats)),
                ("Cash & BuckMe", Open(Self::Cash)),
            ],
            Self::BodyStats => &[
                ("Read Attribute Ranks", Do(ReadAttributes)),
                ("Max All Attributes", Do(MaxAttributes)),
                ("Reset Attribute Ranks", Do(ResetAttributes)),
                ("Relationship & Karma", Open(Self::Relationship)),
            ],
            Self::Relationship => &[
                ("Read Relationship", Do(ReadRelationship)),
                ("Set Relationship 25", Do(SetRelationship(25))),
                ("Set Relationship 50", Do(SetRelationship(50))),
                ("Set Relationship 75", Do(SetRelationship(75))),
                ("Set Relationship 100", Do(SetRelationship(100))),
                ("Lock Relationship", Do(ToggleRelationshipLock)),
                ("Criminal Record & Karma", Open(Self::CriminalProfile)),
            ],
            Self::CriminalProfile => &[
                ("Read Profile & Karma", Do(ReadKarma)),
                ("Set Professional", Do(SetKarmaTier(0))),
                ("Set Hardened", Do(SetKarmaTier(1))),
                ("Set Violent", Do(SetKarmaTier(2))),
                ("Set Psycho", Do(SetKarmaTier(3))),
                ("Set Irredeemable", Do(SetKarmaTier(4))),
                ("Clear Irredeemable", Do(ClearIrredeemable)),
                ("Lock Profile & Karma", Do(ToggleKarmaLock)),
            ],
            Self::Cash => &[
                ("Refresh Cash & BuckMe", Do(RefreshCash)),
                ("Add $1,000 Pocket Cash", Do(AddPocket(1_000))),
                ("Add $10,000 Pocket Cash", Do(AddPocket(10_000))),
                ("Remove $1,000 Pocket Cash", Do(RemovePocket(1_000))),
                ("Zero Pocket Cash", Do(ZeroPocket)),
                ("Add $10,000 BuckMe", Do(AddBuckMe(10_000))),
                ("Add $100,000 BuckMe", Do(AddBuckMe(100_000))),
                ("Remove $10,000 BuckMe", Do(RemoveBuckMe(10_000))),
                ("Zero BuckMe", Do(ZeroBuckMe)),
            ],
            Self::Health => &[
                ("Heal & Refill", Do(Heal)),
                ("Refill Stamina", Do(RefillStamina)),
                ("Infinite Stamina", Do(InfiniteStamina)),
                ("Unstick Player", Do(Unstick)),
                ("Refill Focus", Do(RefillFocus)),
                ("Infinite Focus", Do(InfiniteFocus)),
                ("Never Drown", Do(NeverDrown)),
                ("Force Ragdoll", Do(ForceRagdoll)),
            ],
            Self::Movement => &[
                ("Fast Run", Do(FastRun)),
                ("Fast Swim", Do(FastSwim)),
                ("No Ragdoll", Do(NoRagdoll)),
                ("Unflinchable", Do(Unflinchable)),
                ("Drunk Mode", Do(DrunkMode)),
                ("Auto-Clean", Do(AutoClean)),
                ("No Slow-Mo Cams", Do(NoSlowMo)),
            ],
            Self::Wanted => &[
                ("Clear Pursuit", Do(SetWanted(0))),
                ("1 Star", Do(SetWanted(1))),
                ("2 Stars", Do(SetWanted(2))),
                ("3 Stars", Do(SetWanted(3))),
                ("4 Stars", Do(SetWanted(4))),
                ("5 Stars", Do(SetWanted(5))),
                ("6 Stars", Do(SetWanted(6))),
            ],
            Self::Vehicle => &[
                ("Vehicle Spawner", Open(Self::Spawner)),
                ("Repair Vehicle", Do(Repair)),
                ("Clean Vehicle", Do(Clean)),
                ("Start Engine", Do(EngineOn)),
                ("Stop Engine", Do(EngineOff)),
                ("Flip Vehicle Upright", Do(FlipUpright)),
                ("Toggle Door Locks", Do(LockDoors)),
                ("Remove Tracker", Do(RemoveTracker)),
                ("Toggle Bulletproof Tires", Do(BulletproofTires)),
            ],
            Self::Teleport => &[
                ("Teleport to Waypoint", Do(Waypoint)),
                ("Remember Current Location", Do(SaveLocation)),
                ("Return to Remembered Location", Do(ReturnToLocation)),
                ("Waypoint Manager", Open(Self::WaypointManager)),
                ("Saved Locations", Open(Self::SavedLocations)),
            ],
            Self::WaypointManager => &[
                ("Menyoo Landmarks", Open(Self::WaypointPresets)),
                ("Saved Waypoints", Open(Self::SavedWaypoints)),
                ("Save Active Map Pin", Item::SaveWaypoint),
                ("Clear Map Pin", Do(ClearWaypoint)),
            ],
            Self::WaypointPresets | Self::SavedWaypoints => &[],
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
                ("Toggle Freeze Clock", Do(FreezeClock)),
                ("All Weather Presets", Open(Self::WeatherPresets)),
            ],
            Self::Weapons => &[
                ("Refill Current Weapon", Do(RefillAmmo)),
                ("Toggle Infinite Ammo", Do(InfiniteAmmo)),
                ("Toggle No Reload", Do(NoReload)),
            ],
            Self::Spawner | Self::Scripts | Self::SavedLocations | Self::WeatherPresets => &[],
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
    seat: Option<(spawn_seat::Snapshot, preset::VehicleOptions)>,
    seat_ready: bool,
    seat_unavailable: bool,
    status: String,
    pad_previous: u32,
    saved_locations: Vec<locations::Location>,
    player_toggles: [Option<bool>; 2],
    ammo_toggles: [Option<bool>; 2],
    tires: Option<bool>,
    locked: Option<bool>,
    invisible: Option<bool>,
    stamina: Option<bool>,
    focus_infinite: bool,
    never_drown: Option<bool>,
    clock_frozen: Option<bool>,
    movement: [Option<bool>; 7],
    relationship_locked: bool,
    karma_locked: bool,
}

impl Menu {
    fn toggle_indicator(&self, item: Item) -> Option<Option<bool>> {
        let Item::Action(action) = item else {
            return None;
        };
        Some(match action {
            Action::GodMode(_) => self.player_toggles[0],
            Action::NeverWanted(_) => self.player_toggles[1],
            Action::InfiniteAmmo => self.ammo_toggles[0],
            Action::NoReload => self.ammo_toggles[1],
            Action::BulletproofTires => self.tires,
            Action::LockDoors => self.locked,
            Action::Invisibility => self.invisible,
            Action::InfiniteStamina => self.stamina,
            Action::InfiniteFocus => Some(self.focus_infinite),
            Action::NeverDrown => self.never_drown,
            Action::FreezeClock => self.clock_frozen,
            Action::FastRun => self.movement[0],
            Action::FastSwim => self.movement[1],
            Action::NoRagdoll => self.movement[2],
            Action::Unflinchable => self.movement[3],
            Action::DrunkMode => self.movement[4],
            Action::AutoClean => self.movement[5],
            Action::NoSlowMo => self.movement[6],
            Action::ToggleRelationshipLock => Some(self.relationship_locked),
            Action::ToggleKarmaLock => Some(self.karma_locked),
            _ => return None,
        })
    }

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

    fn back_to(&mut self, parent: Page) {
        let child = self.page;
        self.visit(parent);
        if let Some(row) = parent
            .rows()
            .iter()
            .position(|&(_, item)| matches!(item, Item::Page(page) if page == child))
        {
            self.selected = row;
        }
    }

    fn count(&self, vehicles: usize, scripts: usize) -> usize {
        match self.page {
            Page::Spawner => vehicles,
            Page::Scripts => scripts + 1,
            Page::SavedLocations => self.saved_locations.len() + 1,
            Page::SavedWaypoints => self.saved_locations.len() + 1,
            Page::WaypointPresets => waypoints::PRESETS.len(),
            Page::WeatherPresets => pengvin_kit::WEATHERS.len(),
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
                Page::WaypointManager => self.back_to(Page::Teleport),
                Page::WaypointPresets | Page::SavedWaypoints => self.back_to(Page::WaypointManager),
                Page::Relationship => self.back_to(Page::BodyStats),
                Page::CriminalProfile => self.back_to(Page::Relationship),
                Page::Health | Page::Movement | Page::BodyStats | Page::Cash | Page::Wanted => {
                    self.back_to(Page::Player)
                }
                Page::WeatherPresets => self.visit(Page::World),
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
                Page::WaypointPresets => {
                    let [x, y, z] = waypoints::PRESETS[self.selected].1;
                    self.queued = Some(Request::Action(Action::PlaceWaypoint(Vec3::new(x, y, z))));
                }
                Page::SavedWaypoints => {
                    self.queued = Some(match self.selected.checked_sub(1) {
                        Some(index) => {
                            Request::Action(Action::PlaceWaypoint(self.saved_locations[index].pos))
                        }
                        None => Request::SaveWaypoint,
                    });
                }
                Page::WeatherPresets => {
                    self.queued = Some(Request::Action(Action::Weather(
                        pengvin_kit::WEATHERS[self.selected],
                    )));
                }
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
                    Item::SaveWaypoint => self.queued = Some(Request::SaveWaypoint),
                    Item::Action(action) => self.queued = Some(Request::Action(action)),
                },
            },
            _ => {}
        }
    }

    fn report(&mut self, status: impl Into<String>) {
        self.pending = None;
        self.seat = None;
        self.seat_ready = false;
        self.seat_unavailable = false;
        self.status = status.into();
    }

    fn expire_spawn_reply(&mut self, now: Instant) {
        if !self.seat_ready
            && self
                .pending
                .is_some_and(|at| now.duration_since(at) >= SPAWN_TIMEOUT)
        {
            self.report("No spawn reply from PengVIn");
        }
    }

    fn spawn_result(&mut self, payload: &str) {
        if self.pending.is_none() {
            return;
        }
        let message = payload.trim();
        if message == "ok" {
            if self.seat.is_some() {
                self.seat_ready = true;
            } else if self.seat_unavailable {
                self.report("Spawned; this build did not expose the vehicle pool for seating");
            } else {
                self.report("Host reported a vehicle spawn");
            }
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
    seat_in_spawn: Setting<bool>,
    scripts: Vec<macros::Macro>,
    runner: Mutex<Option<macros::Runner>>,
}

impl Menyoo {
    fn dispatch(&self, entry: &Entry, ready: bool) -> Result<(), &'static str> {
        let vehicle = entry.vehicle;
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
        let target = Vec3::new(x, y, z + 0.3);
        {
            let seat_player = self.seat_in_spawn.get();
            let snapshot = seat_player
                .then(|| spawn_seat::Snapshot::take(self.host, player, vehicle.key, target))
                .flatten();
            let mut menu = self.menu.lock().unwrap();
            menu.seat_unavailable = seat_player && snapshot.is_none();
            menu.seat = snapshot.map(|snapshot| (snapshot, entry.options));
        }
        let order = format!("{} {x} {y} {} {heading}", vehicle.key, target.z);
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
                    options: preset::VehicleOptions::default(),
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
            seat_in_spawn: host
                .toggle("seat_in_spawn", "Seat player in spawned vehicle", true)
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
        let (
            request,
            show_weapons,
            show_player,
            show_health,
            show_movement,
            show_relationship,
            show_vehicle,
            show_world,
            seat,
        ) = {
            let mut menu = self.menu.lock().unwrap();
            if menu.open {
                let input = self.host.input();
                if !input.window_focused() {
                    menu.close(self.host);
                } else if !self.passthrough.get() {
                    input.block_title(BLOCK_KEYBOARD | BLOCK_MOUSE | BLOCK_ALL_PAD);
                }
            }
            menu.expire_spawn_reply(Instant::now());
            let request = menu.queued.take();
            if matches!(request, Some(Request::Spawn(_))) {
                menu.pending = Some(Instant::now());
                menu.status = "Waiting for PengVIn to spawn the vehicle...".into();
            }
            (
                request,
                menu.open && matches!(menu.page, Page::Weapons),
                menu.open && matches!(menu.page, Page::Player),
                menu.open && matches!(menu.page, Page::Health),
                menu.open && matches!(menu.page, Page::Movement),
                menu.open && matches!(menu.page, Page::Relationship | Page::CriminalProfile),
                menu.open && matches!(menu.page, Page::Vehicle),
                menu.open && matches!(menu.page, Page::World),
                if std::mem::take(&mut menu.seat_ready) {
                    menu.seat.take()
                } else {
                    None
                },
            )
        };
        if let Some(Request::Spawn(index)) = request {
            // The host may deliver a result synchronously. Do not hold the menu lock.
            if let Err(err) = self.dispatch(&self.entries[index], player_ready) {
                let mut menu = self.menu.lock().unwrap();
                if menu.pending.is_some() {
                    menu.report(err);
                }
            }
        }
        let mut runner = self.runner.lock().unwrap();
        let mut trainer = self.trainer.lock().unwrap();
        match request {
            Some(Request::RunScript(index)) => {
                trainer.cancel_macro_travel(self.host.natives());
                let program = &self.scripts[index];
                *runner = Some(macros::Runner::new(program));
                self.menu.lock().unwrap().status = format!("Running {}", program.name);
            }
            Some(Request::StopScript) => {
                trainer.cancel_macro_travel(self.host.natives());
                self.menu.lock().unwrap().status = if runner.take().is_some() {
                    "Script stopped".into()
                } else {
                    "No script running".into()
                };
            }
            _ => {}
        }
        if runner.is_none()
            && !trainer.active()
            && !show_weapons
            && !show_player
            && !show_health
            && !show_movement
            && !show_relationship
            && !show_vehicle
            && !show_world
            && seat.is_none()
            && !matches!(
                request,
                Some(Request::Action(_) | Request::SaveLocation | Request::SaveWaypoint)
            )
        {
            return;
        }
        let game = self.host.game();
        let ready = player_ready && !game.is_faded_out() && !game.is_switching_character();
        let player = ready
            .then(|| game.player())
            .flatten()
            .filter(|ped| !ped.is_dead());
        let natives = self.host.natives();
        if let Some(status) = trainer.poll_wipe(self.host, player, dt) {
            self.menu.lock().unwrap().status = status.into();
        }
        if let Some(status) = trainer.poll_wanted(player, dt) {
            self.menu.lock().unwrap().status = status;
        }
        if ready && let Some(result) = trainer.confirm_tracker(natives, dt) {
            self.menu.lock().unwrap().status = result.into();
        }
        if let Some((snapshot, options)) = seat {
            let result = (|| {
                let player = player.ok_or("Spawned; player unavailable for identification")?;
                let spawn = snapshot.identify(self.host, player)?;
                spawn.seat(self.host, player)?;
                let vehicle = spawn.cells();
                let applied = options.apply(natives, vehicle);
                if !applied {
                    self.host.log(
                        LogLevel::Warn,
                        "The game refused one or more vehicle preset settings",
                    );
                }
                Ok(if options.disable_tracker != Some(false) {
                    trainer.spawned_tracker(natives, vehicle)
                } else if applied {
                    "Driver seat requested; preset keeps its tracker"
                } else {
                    "Driver seat requested; some preset settings were refused"
                })
            })();
            self.menu
                .lock()
                .unwrap()
                .report(result.unwrap_or_else(|why| why));
        }
        if let Some((source, result)) = trainer.poll_travel(natives, game, player, dt) {
            self.menu.lock().unwrap().status = match (source, result) {
                (ActionSource::Macro, Err(why)) => {
                    *runner = None;
                    format!("Script stopped: {why}")
                }
                (_, Ok(message) | Err(message)) => message.into(),
            };
        }
        if matches!(request, Some(Request::SaveLocation | Request::SaveWaypoint)) {
            let waypoint = matches!(request, Some(Request::SaveWaypoint));
            let pos = if waypoint {
                ready.then(|| game.waypoint()).flatten()
            } else {
                player
                    .filter(|player| player.is_on_foot() && !player.is_swimming())
                    .and_then(|player| player.position())
            };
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
                self.menu.lock().unwrap().status = if waypoint {
                    "Place a map pin first"
                } else {
                    "Stand on foot on dry ground"
                }
                .into();
            }
        } else if let Some(Request::Action(action)) = request {
            let result = player
                .ok_or("Wait until story mode is ready")
                .and_then(|player| {
                    trainer.run(self.host, game, player, action, ActionSource::Menu)
                });
            self.menu.lock().unwrap().status = result.unwrap_or_else(|why| why).into();
        } else if !trainer.travel_active()
            && let Some(player) = player
            && let Some(running) = runner.as_mut()
        {
            use macros::Poll;
            let end = match running.tick(dt) {
                Poll::Notify(message) => {
                    self.host.toast(message, 2500);
                    None
                }
                Poll::Action(action) => trainer
                    .run(self.host, game, player, action, ActionSource::Macro)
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
        // Skip player writes while the title is loading or switching characters.
        if ready {
            trainer.maintain(self.host, natives, player, dt);
        }
        if show_player {
            let invisible = player.and_then(|player| native_actions::invisible(natives, player));
            let mut menu = self.menu.lock().unwrap();
            menu.player_toggles = trainer.player_toggles();
            menu.invisible = invisible;
        }
        if show_health {
            let stamina = player.and_then(|player| {
                native_actions::ped_flag(natives, player, native_actions::INFINITE_STAMINA)
            });
            let never_drown = player.and_then(|player| {
                let water =
                    native_actions::ped_flag(natives, player, native_actions::DROWNS_IN_WATER)?;
                let sinking = native_actions::ped_flag(
                    natives,
                    player,
                    native_actions::DROWNS_IN_SINKING_VEHICLE,
                )?;
                (water == sinking).then_some(!water)
            });
            let mut menu = self.menu.lock().unwrap();
            menu.stamina = stamina;
            menu.focus_infinite = trainer.infinite_focus();
            menu.never_drown = never_drown;
        }
        if show_movement {
            let mut movement = trainer.movement_toggles();
            if let Some(level) =
                player.and_then(|player| native_actions::drunk_level(natives, player))
            {
                movement[4] = Some(level > 0 || movement[4] == Some(true));
            }
            self.menu.lock().unwrap().movement = movement;
        }
        if show_relationship {
            let mut menu = self.menu.lock().unwrap();
            menu.relationship_locked = trainer.relationship_locked();
            menu.karma_locked = trainer.karma_locked();
        }
        if show_vehicle {
            let vehicle = player.and_then(|player| player.vehicle());
            let tires =
                vehicle.and_then(|vehicle| preset::bulletproof_tires(natives, vehicle.cells()));
            let locked = vehicle.and_then(|vehicle| native_actions::doors_locked(natives, vehicle));
            let mut menu = self.menu.lock().unwrap();
            menu.tires = tires;
            menu.locked = locked;
        }
        if show_world {
            let frozen = ready
                .then(|| native_actions::clock_paused(natives))
                .flatten();
            self.menu.lock().unwrap().clock_frozen = frozen;
        }
        if show_weapons {
            let ammo = [false, true].map(|clip| {
                player.and_then(|ped| native_actions::ammo_enabled(natives, ped, clip))
            });
            self.menu.lock().unwrap().ammo_toggles = ammo;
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
        if count > ROWS {
            screen.text(
                x + width - 48.0 * scale,
                y + 32.0 * scale,
                &format!("{}/{}", menu.selected + 1, count),
                0.85 * scale,
                [0.85, 0.89, 1.0, 1.0],
                1,
            );
        }
        for (row, index) in (first..end).enumerate() {
            let label = match menu.page {
                Page::Spawner => self.entries[index].label.as_str(),
                Page::Scripts if index == 0 => "Stop Running Script",
                Page::Scripts => self.scripts[index - 1].name.as_str(),
                Page::SavedLocations if index == 0 => "Save This Location",
                Page::SavedLocations => menu.saved_locations[index - 1].name.as_str(),
                Page::SavedWaypoints if index == 0 => "Save Active Map Pin",
                Page::SavedWaypoints => menu.saved_locations[index - 1].name.as_str(),
                Page::WaypointPresets => waypoints::PRESETS[index].0,
                Page::WeatherPresets => pengvin_kit::WEATHERS[index],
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
            if matches!(options.get(index), Some((_, Item::Page(_)))) {
                screen.text(
                    x + width - 24.0 * scale,
                    top + 4.0 * scale,
                    ">",
                    0.95 * scale,
                    color,
                    1,
                );
            }
            if let Some(value) = options
                .get(index)
                .and_then(|(_, item)| menu.toggle_indicator(*item))
            {
                let (word, fill) = match value {
                    Some(true) => ("ON", [0.10, 0.35, 0.18, 1.0]),
                    Some(false) => ("OFF", [0.29, 0.31, 0.37, 1.0]),
                    None => ("?", [0.35, 0.25, 0.12, 1.0]),
                };
                let badge = x + width - 64.0 * scale;
                screen.rect(
                    badge,
                    top + 3.0 * scale,
                    52.0 * scale,
                    20.0 * scale,
                    fill,
                    3.0 * scale,
                );
                screen.text(
                    badge + 26.0 * scale,
                    top + 4.0 * scale,
                    word,
                    0.85 * scale,
                    [1.0; 4],
                    1,
                );
            }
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
        drop(menu);
        self.trainer.lock().unwrap().shutdown(self.host.natives());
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
                scripts.join("Travel.ms"),
                "teleport 3000 4000 0\nset_time 12:00\n",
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
        for vk in [VK_F7, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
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
    fn acknowledged_spawn_survives_the_reply_deadline() {
        let requested_at = Instant::now();
        let mut menu = Menu {
            pending: Some(requested_at),
            status: "Waiting for PengVIn to spawn the vehicle...".into(),
            ..Menu::default()
        };
        menu.expire_spawn_reply(requested_at + SPAWN_TIMEOUT - Duration::from_millis(1));
        assert!(menu.pending.is_some());

        // The result callback has accepted the reply, but the tick has not seated the player.
        menu.seat_ready = true;
        menu.expire_spawn_reply(requested_at + SPAWN_TIMEOUT);
        assert!(menu.seat_ready);
        assert!(menu.pending.is_some());

        menu.seat_ready = false;
        menu.expire_spawn_reply(requested_at + SPAWN_TIMEOUT);
        assert!(menu.pending.is_none());
        assert_eq!(menu.status, "No spawn reply from PengVIn");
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
        title.answer("0x76405DE098A97F2F", |_| []);
        title.answer("0x9B2B5774602469A3", |args| {
            [if args[2] == 2 {
                u64::from(35.0_f32.to_bits())
            } else {
                0
            }]
        });
        title.answer("0xC3357AF4A6E5DEC9", |_| []);
        title.world().player.health = 31;
        title.world().player.wanted_level = 3;
        assert_eq!(title.press_pad(PAD_OPEN), PAD_OPEN);
        assert_eq!(title.press_pad(PAD_A), PAD_A);
        title.press_pad(PAD_A);
        assert_eq!(title.world().player.health, 200);
        let [a, b] = pengvin_test::PLAYER;
        assert_eq!(
            title.calls("0x76405DE098A97F2F"),
            [vec![a, b, u64::from(100.0_f32.to_bits())]]
        );
        assert_eq!(
            title.calls("0xC3357AF4A6E5DEC9"),
            [vec![a, b, u64::from(35.0_f32.to_bits()), 2]]
        );
        title.press_pad(PAD_DPAD_DOWN);
        title.press_pad(PAD_A);
        assert_eq!(title.world().player.wanted_level, 0);
        title.press_pad(PAD_DPAD_DOWN);
        title.press_pad(PAD_A);
        assert!(title.world().player.invincible);
        assert!(title.draw().texts().contains(&"ON"));
        title.press_pad(PAD_A);
        assert!(!title.world().player.invincible);
        assert!(!title.draw().texts().contains(&"ON"));
    }

    #[test]
    fn health_page_toggles_live_stamina_and_only_unsticks_on_dry_land() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let stamina = Arc::new(AtomicU64::new(0));
        let get = Arc::clone(&stamina);
        title.answer("0x376D4AEC811ACEE7", move |_| [get.load(Relaxed)]);
        let set = Arc::clone(&stamina);
        title.answer("0x40BE3B9CE6EC01B3", move |args| {
            assert_eq!(&args[..2], &pengvin_test::PLAYER);
            assert_eq!(args[2], 540);
            set.store(args[3], Relaxed);
            []
        });
        title.answer("0x834CDF67555CB075", |_| []);
        for vk in [
            VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_DOWN,
            VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(stamina.load(Relaxed), 1);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(stamina.load(Relaxed), 0);
        title.world().player.swimming = true;
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(title.calls("0x834CDF67555CB075").is_empty());
        title.world().player.swimming = false;
        title.press(VK_RETURN);
        let [a, b] = pengvin_test::PLAYER;
        assert_eq!(title.calls("0x834CDF67555CB075"), [vec![a, b, 1, 1]]);
    }

    #[test]
    fn never_drown_does_not_change_stamina_and_ragdoll_uses_relax_params() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let drowns = Arc::new([AtomicU64::new(1), AtomicU64::new(1)]);
        let state = Arc::clone(&drowns);
        title.answer("0x376D4AEC811ACEE7", move |args| {
            let index = match args[2] {
                211 => 0,
                213 => 1,
                _ => return [0],
            };
            [state[index].load(Relaxed)]
        });
        let state = Arc::clone(&drowns);
        title.answer("0x40BE3B9CE6EC01B3", move |args| {
            let index = match args[2] {
                211 => 0,
                213 => 1,
                flag => panic!("unexpected ped flag {flag}"),
            };
            state[index].store(args[3], Relaxed);
            []
        });
        title.answer("0x54B629567F80CD9A", |args| {
            assert_eq!(&args[..2], &pengvin_test::PLAYER);
            // SAFETY: the trainer passes a live aligned RagdollParams for this synchronous call.
            let words = unsafe { std::slice::from_raw_parts(args[2] as *const u32, 32) };
            assert_eq!(&words[..4], &[0x4349_E22B, 4_000, 6_000, 0]);
            assert!(words[4..].iter().all(|&word| word == 0));
            [1]
        });
        for vk in [
            VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_UP,
            VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!([drowns[0].load(Relaxed), drowns[1].load(Relaxed)], [0, 0]);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!([drowns[0].load(Relaxed), drowns[1].load(Relaxed)], [1, 1]);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Ragdoll requested"));
    }

    #[test]
    fn focus_refill_respects_unlock_and_continuous_charge_stops_when_disabled() {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let unlocked = Arc::new(AtomicBool::new(false));
        let state = Arc::clone(&unlocked);
        title.answer("0xA062B76B21937A68", move |_| {
            [u64::from(state.load(Relaxed))]
        });
        let meter = Arc::new(AtomicU32::new(1));
        let state = Arc::clone(&meter);
        title.answer("0xCB46515410D66217", move |_| {
            [u64::from((state.load(Relaxed) as f32).to_bits())]
        });
        let state = Arc::clone(&meter);
        title.answer("0x8C63A2329E25363C", move |args| {
            assert_eq!(&args[..2], &pengvin_test::PLAYER);
            assert_eq!(&args[2..], &[0, u64::from(100.0_f32.to_bits()), 1, 0]);
            state.store((state.load(Relaxed) + 7).min(13), Relaxed);
            []
        });
        title.answer("0x376D4AEC811ACEE7", |_| [0]);
        for vk in [
            VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_UP,
            VK_UP, VK_UP, VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert!(title.calls("0x8C63A2329E25363C").is_empty());
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Focus is unavailable or not unlocked")
        );
        unlocked.store(true, Relaxed);
        title.press(VK_RETURN);
        assert_eq!(meter.load(Relaxed), 13);
        assert_eq!(title.calls("0x8C63A2329E25363C").len(), 3);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        title.wait(600);
        assert!(title.calls("0x8C63A2329E25363C").len() > 4);
        title.press(VK_RETURN);
        let count = title.calls("0x8C63A2329E25363C").len();
        title.wait(600);
        assert_eq!(title.calls("0x8C63A2329E25363C").len(), count);
    }

    #[test]
    fn wanted_picker_sets_six_stars_without_changing_the_cap() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let wanted = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&wanted);
        title.answer("0xF6740262543ACD06", move |_| [read.load(Relaxed)]);
        let clear = Arc::clone(&wanted);
        title.answer("0x6D738559B1B46693", move |_| {
            clear.store(0, Relaxed);
            []
        });
        let write = Arc::clone(&wanted);
        title.answer("0x88C97E5E37D82C5F", move |args| {
            write.store(args[2], Relaxed);
            []
        });
        for vk in [
            VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
        let [a, b] = pengvin_test::PLAYER;
        assert_eq!(title.calls("0x88C97E5E37D82C5F"), [vec![a, b, 6]]);
        assert!(title.calls("0x11DC91E6D75B42D3").is_empty());
        title.wait(300);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Wanted level set to 6 stars")
        );
        title.press(VK_BACK);
        title.press(VK_UP);
        title.press(VK_UP);
        title.press(VK_UP);
        title.press(VK_RETURN);
        title.press(VK_DOWN);
        title.press(VK_DOWN);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        title.press(VK_UP);
        title.press(VK_RETURN);
        assert_eq!(title.calls("0x88C97E5E37D82C5F").len(), 1);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Turn off Never Wanted first")
        );
    }

    #[test]
    fn wanted_picker_clears_before_lowering_and_confirms_the_result() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let wanted = Arc::new(AtomicU64::new(3));
        let read = Arc::clone(&wanted);
        title.answer("0xF6740262543ACD06", move |_| [read.load(Relaxed)]);
        let clear = Arc::clone(&wanted);
        title.answer("0x6D738559B1B46693", move |_| {
            clear.store(0, Relaxed);
            []
        });
        let write = Arc::clone(&wanted);
        title.answer("0x88C97E5E37D82C5F", move |args| {
            write.store(args[2], Relaxed);
            []
        });
        for vk in [
            VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(title.calls("0x6D738559B1B46693").len(), 1);
        let [a, b] = pengvin_test::PLAYER;
        assert_eq!(title.calls("0x88C97E5E37D82C5F"), [vec![a, b, 1]]);
        assert!(title.draw().texts().contains(&"Setting wanted level..."));
        title.wait(300);
        assert!(title.draw().texts().contains(&"Wanted level set to 1 star"));
    }

    #[test]
    fn waypoint_manager_places_presets_and_saved_pins_without_moving_the_player() {
        let title = Title::start::<Menyoo>();
        title.answer("0x43D5F41AED047FF0", |_| []);
        title.answer("0xFDF2CBC60573BE17", |_| []);
        let origin = title.world().player.position;
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_RETURN, VK_RETURN, VK_RETURN,
        ] {
            title.press(vk);
        }
        let unpacked = |pos: [f32; 3]| {
            let [x, y, z] = pos.map(|axis| u64::from(axis.to_bits()));
            vec![x, y, z, 0]
        };
        assert_eq!(
            title.calls("0x43D5F41AED047FF0"),
            [unpacked(waypoints::PRESETS[0].1)]
        );
        for vk in [VK_BACK, VK_DOWN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Place a map pin first"));
        let pin = [125.5, -540.25, 2.0];
        title.world().waypoint = Some(pin);
        title.press(VK_RETURN);
        let saved = locations::load(&title.data_dir().join("Favourites.ini")).unwrap();
        assert_eq!(saved[0].pos, Vec3::new(pin[0], pin[1], pin[2]));
        for vk in [VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(title.calls("0x43D5F41AED047FF0")[1], unpacked(pin));
        for vk in [VK_BACK, VK_DOWN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(title.calls("0xFDF2CBC60573BE17"), [Vec::<u64>::new()]);
        assert_eq!(title.world().player.position, origin);
    }

    #[test]
    fn wipe_heat_is_separate_and_refuses_an_unrecognized_title() {
        let title = Title::builder()
            .host(|host| host.title_timestamp = 0)
            .start::<Menyoo>();
        title.world().player.wanted_level = 3;
        for vk in [VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(title.world().player.wanted_level, 3);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Wipe Heat is unavailable on this title build")
        );
    }

    #[test]
    fn wipe_heat_holds_then_restores_the_existing_cap_and_retries_reacquisition() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::builder()
            .host(|host| host.title_timestamp = 1_794_606_036)
            .start::<Menyoo>();
        let cap = Arc::new(AtomicU64::new(4));
        let read = Arc::clone(&cap);
        let write = Arc::clone(&cap);
        title.answer("0x1D4867B52FB3052E", move |_| [read.load(Relaxed)]);
        title.answer("0x11DC91E6D75B42D3", move |args| {
            write.store(args[0], Relaxed);
            []
        });
        title.world().player.wanted_level = 3;
        for vk in [VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Clearing pursuit and heat...")
        );
        assert_eq!(title.world().player.wanted_level, 0);
        assert_eq!(cap.load(Relaxed), 0);
        title.world().player.wanted_level = 2;
        title.frame();
        assert_eq!(title.world().player.wanted_level, 0);
        title.wait(1100);
        assert_eq!(cap.load(Relaxed), 4);
        title.world().player.wanted_level = 1;
        title.frame();
        assert_eq!(cap.load(Relaxed), 0);
        title.wait(1100);
        assert_eq!(cap.load(Relaxed), 4);
        title.world().player.wanted_level = 1;
        title.frame();
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Police reacquired you; break line of sight and retry")
        );
        assert_eq!(
            title.calls("0x11DC91E6D75B42D3"),
            [vec![0], vec![4], vec![0], vec![4]]
        );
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
    }

    fn scene_fixture(title: &Title) -> Arc<std::sync::atomic::AtomicBool> {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let active = Arc::new(AtomicBool::new(false));
        let query = Arc::clone(&active);
        title.answer("0x3888A0D530BA20AF", move |_| [query.load(Relaxed).into()]);
        let start = Arc::clone(&active);
        title.answer("0x40D0E830AEC0755A", move |args| {
            assert_eq!(f32::from_bits(args[0] as u32), 3000.0);
            assert_eq!(f32::from_bits((args[0] >> 32) as u32), 4000.0);
            start.store(true, Relaxed);
            [1]
        });
        title.answer("0x9D5FCC36F5C8DF0E", |_| []);
        let stop = Arc::clone(&active);
        title.answer("0x63C1863CA574FEE6", move |_| {
            stop.store(false, Relaxed);
            []
        });
        title.world().waypoint = Some([3000.0, 4000.0, 0.0]);
        title.world().ground = None;
        active
    }

    #[test]
    fn distant_teleport_preserves_origin_until_collision_is_ready() {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let active = scene_fixture(&title);
        let ready = Arc::new(AtomicBool::new(false));
        let query = Arc::clone(&ready);
        title.answer("0xA3F8F868F6F608E4", move |_| [query.load(Relaxed).into()]);
        let from = title.world().player.position;
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(active.load(Relaxed));
        assert_eq!(title.world().player.position, from);
        title.world().ground = Some(17.0);
        title.frame();
        assert_eq!(title.world().player.position, from);
        ready.store(true, Relaxed);
        title.frame();
        assert_eq!(title.world().player.position, [3000.0, 4000.0, 17.5]);
        assert!(!active.load(Relaxed));
    }

    #[test]
    fn failed_distant_teleport_stops_its_scene_and_keeps_origin() {
        use std::sync::atomic::Ordering::Relaxed;
        let title = Title::start::<Menyoo>();
        let active = scene_fixture(&title);
        title.answer("0xA3F8F868F6F608E4", |_| [0]);
        let from = title.world().player.position;
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        title.wait(8100);
        assert!(!active.load(Relaxed));
        assert_eq!(title.world().player.position, from);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Destination ground did not load; player was not moved")
        );
    }

    #[test]
    fn manual_teleport_timeout_leaves_the_running_macro_intact() {
        use std::sync::atomic::Ordering::Relaxed;
        let title = Title::start::<MenyooWithMacro>();
        let active = scene_fixture(&title);
        title.answer("0xA3F8F868F6F608E4", |_| [0]);
        let from = title.world().player.position;
        for vk in [VK_F7, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        for vk in [VK_BACK, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(active.load(Relaxed));
        title.wait(8100);
        assert!(!active.load(Relaxed));
        assert_eq!(title.world().player.position, from);
        title.wait(400);
        assert_eq!(title.world().clock, [23, 15, 0]);
    }

    #[test]
    fn stopping_or_replacing_a_macro_cancels_its_pending_teleport() {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        for replace in [false, true] {
            let title = Title::start::<MenyooWithMacro>();
            let active = scene_fixture(&title);
            let ready = Arc::new(AtomicBool::new(false));
            let query = Arc::clone(&ready);
            title.answer("0xA3F8F868F6F608E4", move |_| [query.load(Relaxed).into()]);
            let from = title.world().player.position;
            for vk in [VK_F7, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_RETURN] {
                title.press(vk);
            }
            assert!(active.load(Relaxed));
            title.press(VK_UP);
            if !replace {
                title.press(VK_UP);
            }
            title.world().ground = Some(17.0);
            ready.store(true, Relaxed);
            title.press(VK_RETURN);
            title.wait(400);
            assert!(!active.load(Relaxed));
            assert_eq!(title.world().player.position, from);
            if replace {
                assert_eq!(title.world().clock, [23, 15, 0]);
            } else {
                assert!(title.draw().texts().contains(&"Script stopped"));
            }
        }
    }

    #[test]
    fn vehicle_tools_repair_and_clean_the_current_car() {
        let title = Title::start::<Menyoo>();
        title.answer("0xB0DB962C379802EB", |_| [0]);
        title.answer("0x04A118052839F2CC", |_| [1]);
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
    fn player_invisibility_round_trips_through_the_menu() {
        let title = Title::start::<Menyoo>();
        for vk in [VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert!(!title.world().player.visible);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert!(title.world().player.visible);
        assert!(!title.draw().texts().contains(&"ON"));
    }

    #[test]
    fn clock_freeze_follows_live_state_and_resumes() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let paused = Arc::new(AtomicU64::new(1));
        let live = Arc::clone(&paused);
        title.answer("0xE140157F368C1995", move |_| [live.load(Relaxed)]);
        let live = Arc::clone(&paused);
        title.answer("0x6D40C881B2E5A6F3", move |args| {
            live.store(args[0], Relaxed);
            []
        });
        for vk in [VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_UP, VK_UP] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(paused.load(Relaxed), 0);
        assert!(title.draw().texts().contains(&"OFF"));
        title.press(VK_RETURN);
        assert_eq!(paused.load(Relaxed), 1);
    }

    #[test]
    fn door_lock_toggle_preserves_special_modes() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        title.answer("0x04A118052839F2CC", |_| [1]);
        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        let state = Arc::new(AtomicU64::new(11));
        let live = Arc::clone(&state);
        title.answer("0xB0DB962C379802EB", move |_| [live.load(Relaxed)]);
        let live = Arc::clone(&state);
        title.answer("0xF8A2AA2669087595", move |args| {
            assert_eq!(&args[..2], &pengvin_test::VEHICLE);
            live.store(args[2], Relaxed);
            []
        });
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.calls("0xF8A2AA2669087595").is_empty());
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Door lock state unavailable or controlled by the game")
        );
        state.store(0, Relaxed);
        title.press(VK_RETURN);
        assert_eq!(state.load(Relaxed), 2);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(state.load(Relaxed), 1);
        assert!(!title.draw().texts().contains(&"ON"));
    }

    #[test]
    fn upright_reports_when_ground_placement_fails() {
        let title = Title::start::<Menyoo>();
        title.answer("0x04A118052839F2CC", |_| [1]);
        title.answer("0xB0DB962C379802EB", |_| [0]);
        for vk in [
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert!(title.calls("0xFE1F80AD8D9CCCDA").is_empty());
        assert!(title.draw().texts().contains(&"Get in a vehicle first"));

        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        title.answer("0xFE1F80AD8D9CCCDA", |_| [0]);
        title.press(VK_RETURN);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Could not place the vehicle upright; try on clear ground")
        );

        title.answer("0xFE1F80AD8D9CCCDA", |_| [1]);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Vehicle placed upright"));
    }

    #[test]
    fn bulletproof_tires_updates_the_occupied_vehicle_and_badge() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        title.answer("0xB0DB962C379802EB", |_| [0]);
        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        let can_burst = Arc::new(AtomicU64::new(1));
        let state = Arc::clone(&can_burst);
        title.answer("0x04A118052839F2CC", move |_| [state.load(Relaxed)]);
        let state = Arc::clone(&can_burst);
        title.answer("0xCAEF901A142F5B16", move |args| {
            assert_eq!(&args[..2], &pengvin_test::VEHICLE);
            state.store(args[2], Relaxed);
            []
        });
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(can_burst.load(Relaxed), 0);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(can_burst.load(Relaxed), 1);
        assert!(title.draw().texts().contains(&"OFF"));
    }

    #[test]
    fn weather_catalog_can_select_a_preset_outside_the_shortcuts() {
        let title = Title::start::<Menyoo>();
        title.answer("0xE140157F368C1995", |_| [0]);
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_UP, VK_RETURN, VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert!(title.world().weather_is("sandstorm"));
        assert!(title.world().weather_is_kept);
        title.press(VK_BACK);
        title.press(VK_NEXT);
        title.press(VK_RETURN);
        assert!(!title.world().weather_is_kept);
    }

    #[test]
    fn world_controls_set_time_then_release_owned_weather() {
        let title = Title::start::<Menyoo>();
        title.answer("0xE140157F368C1995", |_| [0]);
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_RETURN, VK_NEXT, VK_RETURN,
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
        title.answer("0xB0DB962C379802EB", |_| [0]);
        title.answer("0x04A118052839F2CC", |_| [1]);
        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        let slot = Arc::new(AtomicU64::new(0x3A40_2C7E));
        let read = Arc::clone(&slot);
        title.answer("0x5F92584040AFFA8B", move |_| [read.load(Relaxed)]);
        title.answer("0xBAF45734DD937C4E", |_| []);
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_RETURN] {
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
    fn overlapping_spawned_tracker_removals_are_both_confirmed() {
        const FIRST: [u64; 2] = [1000, 2];
        const SECOND: [u64; 2] = [2000, 2];

        struct OverlappingSpawns(Host, Mutex<(Trainer, bool)>);
        impl NativeMod for OverlappingSpawns {
            fn init(host: Host) -> Result<Self, String> {
                Ok(Self(host, Mutex::default()))
            }

            fn tick(&self, _: u32, dt: f64, _: bool) {
                let mut state = self.1.lock().unwrap();
                let (trainer, started) = &mut *state;
                let natives = self.0.natives();
                if std::mem::replace(started, true) {
                    trainer.confirm_tracker(natives, dt);
                } else {
                    trainer.spawned_tracker(natives, FIRST);
                    trainer.spawned_tracker(natives, SECOND);
                }
            }
        }

        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let title = Title::start::<OverlappingSpawns>();
        let first_removed = Arc::new(AtomicBool::new(false));
        let second_removed = Arc::new(AtomicBool::new(false));
        let (first, second) = (Arc::clone(&first_removed), Arc::clone(&second_removed));
        title.answer("0x5F92584040AFFA8B", move |args| {
            let removed = if args[..2] == FIRST { &first } else { &second };
            [if removed.load(Relaxed) {
                0
            } else {
                0x3A40_2C7E
            }]
        });
        title.answer("0xBAF45734DD937C4E", move |args| {
            let removed = if args[..2] == FIRST {
                &first_removed
            } else {
                &second_removed
            };
            removed.store(true, Relaxed);
            []
        });
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        title.wait(600);

        let reads = title.calls("0x5F92584040AFFA8B");
        for vehicle in [FIRST, SECOND] {
            assert_eq!(reads.iter().filter(|args| args[..2] == vehicle).count(), 2);
        }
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
        title.answer("0xA4B340BDB0255DE6", |_| [0]);
        for vk in [VK_F7, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(state.load(Relaxed), 1);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(state.load(Relaxed), 0);
        assert!(!title.draw().texts().contains(&"ON"));
    }

    fn open_movement(title: &Title) {
        for vk in [
            VK_F7, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
    }

    #[test]
    fn movement_toggles_apply_and_restore_native_effects() {
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let move_rate = Arc::new(AtomicU64::new(0));
        let state = Arc::clone(&move_rate);
        title.answer("0x5AF5C62EF7A407F0", move |args| {
            state.store(args[2], Relaxed);
            []
        });
        let cleared = Arc::new(AtomicU64::new(0));
        let state = Arc::clone(&cleared);
        title.answer("0xA61F8F084BE6748A", move |_| {
            state.store(1, Relaxed);
            []
        });
        title.answer("0xA95AB1D54ED7C88F", |_| []);
        title.answer("0x16F545DA2066C11A", |_| []);
        let original: Vec<(u32, bool)> = native_actions::NO_HIT_REACTIONS_FLAGS
            .iter()
            .map(|&(flag, when_on)| {
                let value = match flag {
                    26 => true,
                    198 => false,
                    _ => !when_on,
                };
                (flag, value)
            })
            .collect();
        let flags = Arc::new(Mutex::new(original.clone()));
        let reader = Arc::clone(&flags);
        title.answer("0x376D4AEC811ACEE7", move |args| {
            let flag = args[2] as u32;
            [reader
                .lock()
                .unwrap()
                .iter()
                .any(|&(id, on)| id == flag && on)
                .into()]
        });
        let writer = Arc::clone(&flags);
        title.answer("0x40BE3B9CE6EC01B3", move |args| {
            let flag = args[2] as u32;
            let on = args[3] != 0;
            if let Some((_, value)) = writer
                .lock()
                .unwrap()
                .iter_mut()
                .find(|(id, _)| *id == flag)
            {
                *value = on;
            }
            []
        });
        title.answer("0xA4FB052CBF9330AA", |_| []);
        title.answer("0x11F9F41C1A1C8E20", |_| []);
        title.answer("0xBC408BA01CA9B0AA", |_| [0]);
        title.answer("0x5A5BA7E8701DD98A", |_| []);
        title.answer("0x597BAD5A9A7A26AA", |_| []);
        title.answer("0x255BC181638DF889", |_| []);
        title.answer("0xEBD9415696ACCF5C", |_| []);
        title.answer("0xFDF5C2281251A7EC", |_| []);
        title.answer("0xAC6FA54338A21472", |_| [u64::from(0.25_f32.to_bits())]);
        title.answer("0xAF7AB7A9697D509F", |_| []);
        open_movement(&title);
        title.press(VK_RETURN);
        assert_eq!(
            move_rate.load(Relaxed),
            u64::from(1.5_f32.to_bits()),
            "Fast Run should set a 1.5x move rate"
        );
        assert!(title.draw().texts().contains(&"ON"));
        title.world().player.swimming = true;
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert_eq!(
            move_rate.load(Relaxed),
            u64::from(1.6_f32.to_bits()),
            "Fast Swim should set a 1.6x move rate while swimming"
        );
        title.press(VK_RETURN);
        assert_eq!(cleared.load(Relaxed), 1);
        title.world().player.swimming = false;
        title.press(VK_UP);
        title.press(VK_RETURN);
        title.press(VK_DOWN);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(
            title
                .calls("0xA95AB1D54ED7C88F")
                .iter()
                .any(|args| args[2] == 0)
        );
        assert!(
            title
                .calls("0x16F545DA2066C11A")
                .iter()
                .any(|args| args[2] == 0)
        );
        title.press(VK_RETURN);
        assert!(
            title
                .calls("0xA95AB1D54ED7C88F")
                .iter()
                .any(|args| args[2] == 1)
        );
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(
            title
                .calls("0x40BE3B9CE6EC01B3")
                .iter()
                .any(|args| { args[2] == 209 && args[3] == 1 })
        );
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(
            title
                .calls("0xA4FB052CBF9330AA")
                .iter()
                .any(|args| { args[2] == 1 && args[3] == u64::from(2.0_f32.to_bits()) })
        );
        title.press(VK_RETURN);
        assert!(
            title
                .calls("0x11F9F41C1A1C8E20")
                .iter()
                .any(|args| args[..2] == pengvin_test::PLAYER)
        );
        title.press(VK_DOWN);
        title.world().vehicle = Some(pengvin_test::Vehicle {
            dirt: 1.0,
            ..Default::default()
        });
        title.press(VK_RETURN);
        for native in [
            "0x5A5BA7E8701DD98A",
            "0x597BAD5A9A7A26AA",
            "0x255BC181638DF889",
            "0xEBD9415696ACCF5C",
        ] {
            assert!(
                title
                    .calls(native)
                    .iter()
                    .any(|args| args[..2] == pengvin_test::PLAYER),
                "{native} should clean the player"
            );
        }
        assert!(
            title
                .calls("0xFDF5C2281251A7EC")
                .iter()
                .any(|args| { args[..2] == pengvin_test::PLAYER && args[2] == 17 })
        );
        assert_eq!(title.world().vehicle.as_ref().unwrap().dirt, 0.0);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(
            title
                .calls("0xAF7AB7A9697D509F")
                .iter()
                .any(|args| args[0] == u64::from(1.0_f32.to_bits()))
        );
        for _ in 0..3 {
            title.press(VK_UP);
        }
        title.press(VK_RETURN);
        assert_eq!(*flags.lock().unwrap(), original);
    }

    #[test]
    fn drunk_mode_toggles_from_effective_state_and_reapplies() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        let level = Arc::new(AtomicU64::new(2));
        let read = Arc::clone(&level);
        title.answer("0xBC408BA01CA9B0AA", move |_| [read.load(Relaxed)]);
        let write = Arc::clone(&level);
        title.answer("0xA4FB052CBF9330AA", move |_| {
            write.store(2, Relaxed);
            []
        });
        let reset = Arc::clone(&level);
        title.answer("0x11F9F41C1A1C8E20", move |_| {
            reset.store(0, Relaxed);
            []
        });
        open_movement(&title);
        for _ in 0..4 {
            title.press(VK_DOWN);
        }
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(level.load(Relaxed), 0);
        assert!(!title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(level.load(Relaxed), 2);
        level.store(0, Relaxed);
        title.wait(400);
        assert_eq!(level.load(Relaxed), 2);
    }

    #[test]
    fn karma_profile_sets_tiers_clears_irredeemable_and_restores_lock() {
        use std::sync::Mutex;
        let title = Title::start::<Menyoo>();
        title.answer("0x26A8372BB81C7A4F", |_| [0]);
        title.answer("0x6BB683FC651CCE47", |_| [0x072B_3FF4]);
        let state = Arc::new(Mutex::new((0.0_f32, 0_i32)));
        let read = Arc::clone(&state);
        title.answer("0xDBC5FD94E329B1B7", move |_| {
            let (score, _) = *read.lock().unwrap();
            [u64::from(score.to_bits())]
        });
        let read = Arc::clone(&state);
        title.answer("0x8E7E5529D775CC9F", move |_| {
            [read.lock().unwrap().1 as u64]
        });
        title.answer("0x6FD083FFCF8D1155", |_| [7]);
        let write = Arc::clone(&state);
        title.answer("0x4FA3A918D3A62600", move |args| {
            write.lock().unwrap().0 = f32::from_bits(args[1] as u32);
            []
        });
        let write = Arc::clone(&state);
        title.answer("0xB99BA0E3611EFFBB", move |args| {
            write.lock().unwrap().1 = args[1] as i32;
            []
        });
        let set = |tier: i32| {
            title
                .run(|| {
                    let host = title.host();
                    let player = host.game().player().unwrap();
                    karma::set_tier(host.natives(), player, tier)
                })
                .unwrap()
        };
        assert_eq!(set(0).score, 0.0);
        assert_eq!(state.lock().unwrap().1, 0);
        assert_eq!(set(1).score, -26.0);
        assert_eq!(set(4).condition, 3);
        let cleared = title
            .run(|| {
                let host = title.host();
                let player = host.game().player().unwrap();
                karma::clear_irredeemable(host.natives(), player)
            })
            .unwrap();
        assert_eq!((cleared.score, cleared.condition), (0.0, 0));
        *state.lock().unwrap() = (-56.0, 0);
        title.run(|| {
            let host = title.host();
            let player = host.game().player().unwrap();
            let profile = karma::read(host.natives(), player).unwrap();
            let lock = karma::lock(profile);
            *state.lock().unwrap() = (0.0, 0);
            karma::restore(host.natives(), lock).unwrap();
        });
        assert_eq!(*state.lock().unwrap(), (-56.0, 0));
    }

    #[test]
    fn cash_page_reads_live_pocket_buckme_and_stash_balances() {
        let title = Title::start::<Menyoo>();
        title.answer("0x5C09919CEC2DCB5D", |_| [0xC000_0002]);
        title.answer("0xF130826A5222E183", |args| {
            assert_eq!(args[0], 0xC000_0002);
            assert_eq!(args[1], 0x7C40_7083);
            let amount = match args[2] {
                0x96F2_DE61 => 1250,
                0x545A_A73A => 450000,
                0xA176_8710 => 75,
                pathset => panic!("unexpected pathset {pathset:#x}"),
            };
            [amount]
        });
        for vk in [VK_F7, VK_RETURN, VK_UP, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(
            title.take_toasts(),
            ["Pocket $1250 | BuckMe $450000 | Stash $75"]
        );
        assert!(title.draw().texts().contains(&"Cash and BuckMe refreshed"));
    }

    #[test]
    fn cash_page_exposes_guarded_add_remove_and_zero_actions() {
        let title = Title::start::<Menyoo>();
        for vk in [VK_F7, VK_RETURN, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert!(
            title
                .draw()
                .texts()
                .iter()
                .any(|line| line.contains("Cash editing is unavailable"))
        );
    }

    #[test]
    fn body_stats_page_reads_maxes_and_resets_attributes() {
        use std::sync::Mutex;
        let title = Title::start::<Menyoo>();
        let attrs = Arc::new(Mutex::new([25i32; 13]));
        let reading = Arc::clone(&attrs);
        title.answer("0xD6FBF21F5B371DC1", move |args| {
            let attribute = args[2] as u32;
            let index = stock_stats::ATTRIBUTES
                .iter()
                .position(|&(id, _)| id == attribute)
                .expect("known attribute");
            [reading.lock().unwrap()[index] as u64]
        });
        let writing = Arc::clone(&attrs);
        title.answer("0xA2B82B1AA25ED1FD", move |args| {
            let attribute = args[2] as u32;
            let index = stock_stats::ATTRIBUTES
                .iter()
                .position(|&(id, _)| id == attribute)
                .expect("known attribute");
            writing.lock().unwrap()[index] = args[3] as i32;
            []
        });
        let resetting = Arc::clone(&attrs);
        title.answer("0x89BDC75BE9528797", move |_| {
            *resetting.lock().unwrap() = [50i32; 13];
            []
        });
        for vk in [VK_F7, VK_RETURN, VK_UP, VK_UP, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        let toast = title.take_toasts().pop().unwrap();
        assert!(toast.contains("Health 25") && toast.contains("Muscle 25"));
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Attributes raised"));
        assert!(attrs.lock().unwrap().iter().all(|&rank| rank == 100));
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Attribute ranks reset"));
        assert!(attrs.lock().unwrap().iter().all(|&rank| rank == 50));
    }

    #[test]
    fn max_attributes_requires_every_rank_to_read_back_at_100() {
        use std::sync::Mutex;
        let title = Title::start::<Menyoo>();
        let attrs = Arc::new(Mutex::new([25i32; 13]));
        let reading = Arc::clone(&attrs);
        title.answer("0xD6FBF21F5B371DC1", move |args| {
            let attribute = args[2] as u32;
            let index = stock_stats::ATTRIBUTES
                .iter()
                .position(|&(id, _)| id == attribute)
                .expect("known attribute");
            [reading.lock().unwrap()[index] as u64]
        });
        let writing = Arc::clone(&attrs);
        title.answer("0xA2B82B1AA25ED1FD", move |args| {
            let attribute = args[2] as u32;
            let index = stock_stats::ATTRIBUTES
                .iter()
                .position(|&(id, _)| id == attribute)
                .expect("known attribute");
            if index < 6 {
                writing.lock().unwrap()[index] = args[3] as i32;
            }
            []
        });
        for vk in [VK_F7, VK_RETURN, VK_UP, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert!(
            title
                .draw()
                .texts()
                .iter()
                .any(|line| line.contains("The game refused the attribute changes"))
        );
    }

    #[test]
    fn refill_updates_the_current_weapons_reserve_before_refilling_clip() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        title.world().player.weapon = Some(0x5875_B5DC);
        title.answer("0xBA8D5AFA8221D032", |_| [0]);
        title.answer("0xA4B340BDB0255DE6", |_| [0]);
        title.answer("0xCD94608B80152C74", |args| {
            assert_eq!(args[2], 0x5875_B5DC);
            [0x1234]
        });
        title.answer("0x85DF36CC23E9EDD3", |args| {
            assert_eq!(args[3], 0x5875_B5DC);
            // SAFETY: the MAX_AMMO call hands the native a live writable int.
            unsafe {
                (args[2] as *mut i32).write(100);
            }
            [1]
        });
        let ammo = Arc::new(AtomicU64::new(0));
        let reserve = Arc::clone(&ammo);
        title.answer("0xEE189281A02E1E0F", move |args| {
            assert_eq!(&args[2..], &[0x1234, 100, 0]);
            reserve.store(args[3], Relaxed);
            []
        });
        title.answer("0x543FAA0BF5D54848", move |_| {
            assert_eq!(ammo.load(Relaxed), 100);
            [1]
        });
        for vk in [VK_F7, VK_UP, VK_UP, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Ammo refilled"));
    }
}
