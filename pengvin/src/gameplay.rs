use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::*;

use crate::camera::Camera;
use crate::native_actions::{self, TrackerCheck};

#[derive(Clone, Copy)]
pub enum Action {
    Heal,
    ClearWanted,
    GodMode(Option<bool>),
    NeverWanted(Option<bool>),
    Repair,
    Clean,
    EngineOn,
    EngineOff,
    RemoveTracker,
    RefillAmmo,
    InfiniteAmmo,
    NoReload,
    ToggleFreecam,
    SetTime(u32, u32, u32),
    SetTimeScale(f32),
    Travel(Vec3),
    Weather(&'static str),
    ReleaseWeather,
    Waypoint,
    SaveLocation,
    ReturnToLocation,
}

#[derive(Default)]
pub struct Trainer {
    god_mode: bool,
    protected: Option<Entity>,
    never_wanted: bool,
    weather_held: bool,
    location: Option<(Vec3, f32)>,
    tracker_check: Option<TrackerCheck>,
    camera: Option<Camera>,
}

impl Trainer {
    pub fn active(&self) -> bool {
        self.god_mode
            || self.protected.is_some()
            || self.never_wanted
            || self.tracker_check.is_some()
            || self.camera.is_some()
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
        let result = self.tracker_check.as_mut()?.result(natives, dt)?;
        self.tracker_check = None;
        Some(result)
    }

    pub fn update_camera(&mut self, host: Host, ready: bool, menu_open: bool, dt: f64) {
        if !ready {
            if let Some(camera) = self.camera.take() {
                camera.stop(host.natives());
            }
        } else if !menu_open
            && let Some(camera) = self.camera.as_mut()
            && camera.rendering(host.natives())
        {
            camera.controls(host, dt);
        }
    }

    pub fn run(
        &mut self,
        host: Host,
        game: Game,
        player: Player,
        action: Action,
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
                "Wanted level cleared"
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
            RemoveTracker => {
                let vehicle = player.vehicle().ok_or("Get in the tracked vehicle first")?;
                if self.tracker_check.is_some() {
                    return Err("Wait for the tracker check to finish");
                }
                self.tracker_check = TrackerCheck::start(natives, vehicle)?;
                if self.tracker_check.is_some() {
                    "Tracker removal requested; checking"
                } else {
                    "No tracker fitted"
                }
            }
            RefillAmmo => return native_actions::refill(natives, player),
            InfiniteAmmo | NoReload => {
                return native_actions::toggle_ammo(natives, player, matches!(action, NoReload));
            }
            ToggleFreecam => {
                if let Some(camera) = self.camera.take() {
                    camera.stop(natives);
                    "Gameplay camera restored"
                } else {
                    self.camera = Some(Camera::start(host)?);
                    "Close menu: WASD, Q/E, arrows, Shift"
                }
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
                // Do not guess a height or move into an area without collision.
                let z = game
                    .ground_below(Vec3::new(at.x, at.y, at.z + 120.0))
                    .ok_or("Destination ground is not loaded")?;
                player.set_position(Vec3::new(at.x, at.y, z + 0.5));
                if let Some(heading) = heading {
                    player.set_heading(heading);
                }
                "Teleported"
            }
        };
        Ok(note)
    }
}
