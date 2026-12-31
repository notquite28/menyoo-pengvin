use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::*;

use crate::heat;
use crate::native_actions::{self, TrackerCheck};
use crate::pursuit::{Progress, PursuitWipe};
use crate::travel;

#[derive(Clone, Copy)]
pub enum Action {
    Heal,
    ClearWanted,
    WipeHeat,
    GodMode(Option<bool>),
    NeverWanted(Option<bool>),
    Repair,
    Clean,
    EngineOn,
    EngineOff,
    RemoveTracker,
    BulletproofTires,
    LockDoors,
    FlipUpright,
    Invisibility,
    FreezeClock,
    RefillAmmo,
    InfiniteAmmo,
    NoReload,
    SetTime(u32, u32, u32),
    SetTimeScale(f32),
    Travel(Vec3),
    Weather(&'static str),
    ReleaseWeather,
    Waypoint,
    SaveLocation,
    ReturnToLocation,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActionSource {
    Menu,
    Macro,
}

#[derive(Default)]
pub struct Trainer {
    god_mode: bool,
    protected: Option<Entity>,
    never_wanted: bool,
    weather_held: bool,
    location: Option<(Vec3, f32)>,
    tracker_checks: Vec<TrackerCheck>,
    travel: Option<(ActionSource, travel::Travel)>,
    pursuit_wipe: Option<PursuitWipe>,
}

impl Trainer {
    pub fn active(&self) -> bool {
        self.god_mode
            || self.protected.is_some()
            || self.never_wanted
            || !self.tracker_checks.is_empty()
            || self.travel.is_some()
            || self.pursuit_wipe.is_some()
    }

    fn protect(&mut self, next: Option<Entity>) {
        if self.protected != next
            && let Some(previous) = self.protected
            && previous.exists()
        {
            previous.set_invincible(false);
        }
        if let Some(next) = next {
            next.set_invincible(true);
        }
        self.protected = next;
    }

    pub fn maintain(&mut self, player: Option<Player>) {
        self.protect(player.filter(|_| self.god_mode).map(|player| **player));
        if self.never_wanted
            && let Some(player) = player
            && player.wanted_level().is_some_and(|stars| stars > 0)
        {
            player.clear_wanted_level();
        }
    }

    pub fn confirm_tracker(&mut self, natives: Natives, dt: f64) -> Option<&'static str> {
        let mut latest = None;
        self.tracker_checks.retain_mut(|check| {
            if let Some(result) = check.result(natives, dt) {
                latest = Some(result);
                false
            } else {
                true
            }
        });
        latest
    }

    pub fn spawned_tracker(&mut self, natives: Natives, vehicle: [u64; 2]) -> &'static str {
        match TrackerCheck::start_for(natives, vehicle) {
            Ok(Some(check)) => {
                self.tracker_checks.push(check);
                "Driver seat requested; checking tracker removal"
            }
            Ok(None) => "Driver seat requested; no tracker fitted",
            Err(why) => why,
        }
    }

    pub fn player_toggles(&self) -> [Option<bool>; 2] {
        [Some(self.god_mode), Some(self.never_wanted)]
    }

    pub fn travel_active(&self) -> bool {
        self.travel.is_some()
    }

    pub fn poll_travel(
        &mut self,
        natives: Natives,
        game: Game,
        player: Option<Player>,
        dt: f64,
    ) -> Option<(ActionSource, Result<&'static str, &'static str>)> {
        let (source, travel) = self.travel.as_mut()?;
        let result = (*source, travel.poll(natives, game, player, dt)?);
        self.travel = None;
        Some(result)
    }

    pub fn cancel_macro_travel(&mut self, natives: Natives) {
        if matches!(self.travel, Some((ActionSource::Macro, _)))
            && let Some((_, travel)) = self.travel.take()
        {
            travel.stop(natives);
        }
    }

    pub fn poll_wipe(
        &mut self,
        host: Host,
        player: Option<Player>,
        dt: f64,
    ) -> Option<&'static str> {
        let wipe = self.pursuit_wipe.as_mut()?;
        let natives = host.natives();
        let result = match wipe.poll(natives, player, dt) {
            Progress::Pending => return None,
            Progress::WipeHeat => {
                let player = player.expect("holding a live player");
                let result = heat::wipe(host, player);
                if result.is_ok() {
                    heat::clean_crime_traces(host, player);
                }
                wipe.finish_hold(natives, result.is_ok());
                return result.err();
            }
            Progress::Finished { traces_cleaned } => {
                let player = player.expect("finished with a live player");
                match heat::wipe(host, player) {
                    Ok(_) => {
                        if !traces_cleaned {
                            heat::clean_crime_traces(host, player);
                        }
                        "Pursuit and player heat cleared"
                    }
                    Err(why) => why,
                }
            }
            Progress::Reacquired => "Police reacquired you; break line of sight and retry",
            Progress::Cancelled => "Heat wipe cancelled when the player changed",
        };
        self.pursuit_wipe = None;
        Some(result)
    }

    pub fn run(
        &mut self,
        host: Host,
        game: Game,
        player: Player,
        action: Action,
        source: ActionSource,
    ) -> Result<&'static str, &'static str> {
        use Action::*;
        let natives = host.natives();
        let note = match action {
            Heal => {
                player.set_health(player.max_health().ok_or("Max health unavailable")?);
                "Health restored"
            }
            ClearWanted => {
                player.clear_wanted_level();
                "Wanted stars cleared; Wipe Heat clears pursuit and heat together"
            }
            WipeHeat => {
                heat::require_supported_title(host)?;
                if self.pursuit_wipe.is_some() {
                    return Err("A heat wipe is already running");
                }
                let wanted = player.wanted_level().ok_or("Wanted level unavailable")?;
                if wanted == 0 {
                    let status = heat::wipe(host, player)?;
                    heat::clean_crime_traces(host, player);
                    return Ok(status);
                }
                self.pursuit_wipe = Some(PursuitWipe::begin(natives, player)?);
                "Clearing pursuit and heat..."
            }
            GodMode(enabled) => {
                self.god_mode = enabled.unwrap_or(!self.god_mode);
                if self.god_mode {
                    "God mode on"
                } else {
                    "God mode off"
                }
            }
            NeverWanted(enabled) => {
                self.never_wanted = enabled.unwrap_or(!self.never_wanted);
                if self.never_wanted {
                    "Never wanted on"
                } else {
                    "Never wanted off"
                }
            }
            Repair | Clean | EngineOn | EngineOff => {
                let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
                match action {
                    Repair => {
                        vehicle.repair();
                        "Vehicle repaired"
                    }
                    Clean => {
                        vehicle.set_dirt(0.0);
                        "Vehicle cleaned"
                    }
                    EngineOn | EngineOff => {
                        let on = matches!(action, EngineOn);
                        vehicle.set_engine_on(on);
                        if on {
                            "Engine started"
                        } else {
                            "Engine stopped"
                        }
                    }
                    _ => unreachable!(),
                }
            }
            LockDoors => {
                let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
                let locked = !native_actions::doors_locked(natives, vehicle)
                    .ok_or("Door lock state unavailable or controlled by the game")?;
                if !native_actions::set_doors_locked(natives, vehicle, locked) {
                    return Err("Game refused to change the door locks");
                }
                if locked {
                    "Vehicle doors locked"
                } else {
                    "Vehicle doors unlocked"
                }
            }
            FlipUpright => {
                let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
                if !native_actions::upright(natives, vehicle) {
                    return Err("Could not place the vehicle upright; try on clear ground");
                }
                "Vehicle placed upright"
            }
            Invisibility => {
                let invisible = !native_actions::invisible(natives, player)
                    .ok_or("Player visibility unavailable")?;
                if !native_actions::set_invisible(natives, player, invisible) {
                    return Err("Game refused to change player visibility");
                }
                if invisible {
                    "Player hidden"
                } else {
                    "Player visible"
                }
            }
            FreezeClock => {
                let paused = !native_actions::clock_paused(natives)
                    .ok_or("Clock pause state unavailable")?;
                if !native_actions::pause_clock(natives, paused) {
                    return Err("Game refused to change the clock");
                }
                if paused {
                    "Clock frozen"
                } else {
                    "Clock resumed"
                }
            }
            BulletproofTires => {
                let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
                let enabled = !crate::preset::bulletproof_tires(natives, vehicle.cells())
                    .ok_or("Could not read the vehicle's tire state")?;
                if !crate::preset::set_tires(natives, vehicle.cells(), enabled) {
                    return Err("Game refused to change tire protection");
                }
                if enabled {
                    "Bulletproof tires on"
                } else {
                    "Bulletproof tires off"
                }
            }
            RemoveTracker => {
                let vehicle = player.vehicle().ok_or("Get in the tracked vehicle first")?;
                if !self.tracker_checks.is_empty() {
                    return Err("Wait for the tracker check to finish");
                }
                if let Some(check) = TrackerCheck::start(natives, vehicle)? {
                    self.tracker_checks.push(check);
                    "Tracker removal requested; checking"
                } else {
                    "No tracker fitted"
                }
            }
            RefillAmmo => return native_actions::refill(natives, player),
            InfiniteAmmo | NoReload => {
                return native_actions::toggle_ammo(natives, player, matches!(action, NoReload));
            }
            SetTime(hour, minute, second) => {
                game.set_clock(hour, minute, second);
                "Time set"
            }
            SetTimeScale(speed) => {
                // SAFETY: script-thread call with a finite float in 0.1..=1.0 from the parser.
                if !unsafe {
                    natives.call_void(0xAF7A_B7A9_697D_509F, &[u64::from(speed.to_bits())])
                } {
                    return Err("Time scale native unavailable");
                }
                "Time scale set"
            }
            Weather(weather) => {
                game.set_weather(weather);
                self.weather_held = true;
                "Weather set and held"
            }
            ReleaseWeather if self.weather_held => {
                game.release_weather();
                self.weather_held = false;
                "Weather released"
            }
            ReleaseWeather => "Menyoo is not holding the weather",
            SaveLocation => {
                if !player.is_on_foot() || player.is_swimming() {
                    return Err("Stand on foot on dry ground");
                }
                let pos = player.position().ok_or("Player position unavailable")?;
                let heading = player
                    .heading()
                    .filter(|angle| angle.is_finite())
                    .ok_or("Player heading unavailable")?;
                self.location = Some((pos, heading));
                "Location saved for this session"
            }
            Waypoint | ReturnToLocation | Travel(_) => {
                if !player.is_on_foot() || player.is_swimming() {
                    return Err("Stand on foot on dry ground");
                }
                let (at, heading) = match action {
                    Waypoint => (game.waypoint().ok_or("Set a waypoint first")?, None),
                    Travel(at) => (at, None),
                    _ => {
                        let (at, heading) = self.location.ok_or("Save a location first")?;
                        (at, Some(heading))
                    }
                };
                if self.travel.is_some() {
                    return Err("Wait for the current teleport to finish");
                }
                self.travel = travel::Travel::begin(natives, game, player, at, heading)?
                    .map(|travel| (source, travel));
                if self.travel.is_some() {
                    "Loading distant destination..."
                } else {
                    "Teleported"
                }
            }
        };
        Ok(note)
    }
}
