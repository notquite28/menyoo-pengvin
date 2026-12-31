use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::*;

use crate::cash::{self, Bucket};
use crate::heat;
use crate::karma;
use crate::native_actions::{self, TrackerCheck};
use crate::pursuit::{Progress, PursuitWipe};
use crate::{relationship, stock_stats, travel, waypoints};

const WANTED_VERIFY: f64 = 0.25;
const WANTED_TIMEOUT: f64 = 1.5;

struct WantedCheck {
    target: u8,
    elapsed: f64,
}

#[derive(Clone, Copy)]
pub enum Action {
    Heal,
    RefillStamina,
    InfiniteStamina,
    RefillFocus,
    InfiniteFocus,
    FastRun,
    FastSwim,
    NoRagdoll,
    Unflinchable,
    DrunkMode,
    AutoClean,
    NoSlowMo,
    NeverDrown,
    Unstick,
    ForceRagdoll,
    ClearWanted,
    SetWanted(u8),
    PlaceWaypoint(Vec3),
    ClearWaypoint,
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
    ReadAttributes,
    MaxAttributes,
    ResetAttributes,
    RefreshCash,
    AddPocket(i64),
    RemovePocket(i64),
    ZeroPocket,
    AddBuckMe(i64),
    RemoveBuckMe(i64),
    ZeroBuckMe,
    ReadRelationship,
    SetRelationship(i32),
    ToggleRelationshipLock,
    ReadKarma,
    SetKarmaTier(i32),
    ClearIrredeemable,
    ToggleKarmaLock,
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
    infinite_focus: bool,
    focus_wait: f64,
    weather_held: bool,
    location: Option<(Vec3, f32)>,
    fast_run: bool,
    fast_swim: bool,
    no_ragdoll: bool,
    unflinchable: bool,
    drunk_mode: bool,
    auto_clean: bool,
    no_slowmo: bool,
    effect_clock: f64,
    move_player: Option<[u64; 2]>,
    ragdoll_player: Option<[u64; 2]>,
    unflinchable_player: Option<([u64; 2], Vec<(u32, bool)>)>,
    drunk_player: Option<[u64; 2]>,
    last_player: Option<[u64; 2]>,
    relationship_lock: Option<i32>,
    relationship_clock: f64,
    karma_lock: Option<karma::Lock>,
    karma_clock: f64,
    tracker_checks: Vec<TrackerCheck>,
    travel: Option<(ActionSource, travel::Travel)>,
    pursuit_wipe: Option<PursuitWipe>,
    wanted_check: Option<WantedCheck>,
}

impl Trainer {
    pub fn active(&self) -> bool {
        self.god_mode
            || self.protected.is_some()
            || self.never_wanted
            || self.infinite_focus
            || self.fast_run
            || self.fast_swim
            || self.no_ragdoll
            || self.unflinchable
            || self.drunk_mode
            || self.auto_clean
            || self.no_slowmo
            || self.relationship_lock.is_some()
            || self.karma_lock.is_some()
            || !self.tracker_checks.is_empty()
            || self.travel.is_some()
            || self.pursuit_wipe.is_some()
            || self.wanted_check.is_some()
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

    fn refresh_move(&mut self, natives: Natives, player: Player) -> bool {
        let cells = player.cells();
        let rate = if self.fast_swim && player.is_swimming() {
            1.6
        } else if self.fast_run && player.is_on_foot() && !player.is_swimming() {
            1.5
        } else {
            0.0
        };
        if rate > 0.0 {
            if let Some(old) = self.move_player
                && old != cells
            {
                let _ = native_actions::clear_move_rate_cells(natives, old);
            }
            let ok = native_actions::set_move_rate(natives, player, rate);
            self.move_player = Some(cells);
            self.last_player = Some(cells);
            ok
        } else if let Some(old) = self.move_player {
            let ok = if old == cells {
                native_actions::clear_move_rate(natives, player)
            } else {
                native_actions::clear_move_rate_cells(natives, old)
            };
            if ok {
                self.move_player = None;
            }
            ok
        } else {
            true
        }
    }

    fn refresh_ragdoll(&mut self, natives: Natives, player: Player) -> bool {
        let cells = player.cells();
        if self.no_ragdoll || self.unflinchable {
            if let Some(old) = self.ragdoll_player
                && old != cells
            {
                let _ = native_actions::set_ragdoll_cells(natives, old, true);
            }
            let ok = native_actions::set_ragdoll(natives, player, false);
            self.ragdoll_player = Some(cells);
            self.last_player = Some(cells);
            ok
        } else if let Some(old) = self.ragdoll_player {
            let ok = native_actions::set_ragdoll_cells(natives, old, true);
            if ok {
                self.ragdoll_player = None;
            }
            ok
        } else {
            true
        }
    }

    fn refresh_unflinchable(&mut self, natives: Natives, player: Player) -> bool {
        let cells = player.cells();
        if self.unflinchable {
            let snapshot = match self.unflinchable_player.take() {
                Some((old, flags)) if old == cells => Some((old, flags)),
                Some((old, flags)) => {
                    let _ = native_actions::restore_ped_flags_cells(natives, old, &flags);
                    native_actions::snapshot_ped_flags_cells(
                        natives,
                        cells,
                        native_actions::NO_HIT_REACTIONS_FLAGS,
                    )
                    .map(|snapshot| (cells, snapshot))
                }
                None => native_actions::snapshot_ped_flags_cells(
                    natives,
                    cells,
                    native_actions::NO_HIT_REACTIONS_FLAGS,
                )
                .map(|snapshot| (cells, snapshot)),
            };
            let Some(snapshot) = snapshot else {
                return false;
            };
            self.unflinchable_player = Some(snapshot);
            let ok = native_actions::apply_unflinchable_cells(natives, cells, true);
            if ok {
                self.last_player = Some(cells);
            }
            ok
        } else if let Some((old, flags)) = self.unflinchable_player.take() {
            let ok = native_actions::restore_ped_flags_cells(natives, old, &flags);
            if !ok {
                self.unflinchable_player = Some((old, flags));
            }
            ok
        } else {
            true
        }
    }

    fn refresh_drunk(&mut self, natives: Natives, player: Player) -> bool {
        let cells = player.cells();
        if self.drunk_mode {
            if let Some(old) = self.drunk_player
                && old != cells
            {
                let _ = native_actions::set_drunk_cells(natives, old, false);
            }
            let ok = native_actions::set_drunk(natives, player, true);
            self.drunk_player = Some(cells);
            self.last_player = Some(cells);
            ok
        } else if let Some(old) = self.drunk_player {
            let ok = native_actions::set_drunk_cells(natives, old, false);
            if ok {
                self.drunk_player = None;
            }
            ok
        } else {
            true
        }
    }

    fn refresh_effects(&mut self, natives: Natives, player: Player) {
        let cells = player.cells();
        self.last_player = Some(cells);
        self.refresh_move(natives, player);
        self.refresh_ragdoll(natives, player);
        self.refresh_unflinchable(natives, player);
        self.refresh_drunk(natives, player);
        if self.auto_clean {
            self.last_player = Some(cells);
            native_actions::clean_player(natives, player);
            if let Some(vehicle) = player.vehicle() {
                vehicle.set_dirt(0.0);
            }
        }
        if self.no_slowmo
            && let Some(scale) = native_actions::script_time_scale(natives)
            && scale < 0.98
        {
            self.last_player = Some(cells);
            let _ = native_actions::set_time_scale(natives, 1.0);
        }
    }

    pub fn shutdown(&mut self, natives: Natives) {
        if self.last_player.is_none() {
            return;
        }
        if let Some(old) = self.move_player.take() {
            let _ = native_actions::clear_move_rate_cells(natives, old);
        }
        if let Some(old) = self.ragdoll_player.take() {
            let _ = native_actions::set_ragdoll_cells(natives, old, true);
        }
        if let Some((old, flags)) = self.unflinchable_player.take() {
            let _ = native_actions::restore_ped_flags_cells(natives, old, &flags);
        }
        if let Some(old) = self.drunk_player.take() {
            let _ = native_actions::set_drunk_cells(natives, old, false);
        }
        self.karma_lock = None;
    }

    pub fn maintain(&mut self, host: Host, natives: Natives, player: Option<Player>, dt: f64) {
        self.protect(player.filter(|_| self.god_mode).map(|player| **player));
        if self.never_wanted
            && let Some(player) = player
            && player.wanted_level().is_some_and(|stars| stars > 0)
        {
            player.clear_wanted_level();
        }
        if let Some(player) = player {
            self.effect_clock += dt.max(0.0);
            if self.effect_clock >= 0.25 {
                self.effect_clock = 0.0;
                self.refresh_effects(natives, player);
            }
        }
        if let Some(target) = self.relationship_lock {
            self.relationship_clock -= dt.max(0.0);
            if self.relationship_clock <= 0.0 {
                if relationship::read(host, natives).ok() != Some(target) {
                    let _ = relationship::set(host, natives, target);
                }
                self.relationship_clock = 1.0;
            }
        }
        if let Some(lock) = self.karma_lock {
            self.karma_clock -= dt.max(0.0);
            if self.karma_clock <= 0.0 {
                let _ = karma::restore(natives, lock);
                self.karma_clock = 1.0;
            }
        }
        if self.infinite_focus {
            self.focus_wait -= dt.max(0.0);
            if self.focus_wait <= 0.0
                && let Some(player) = player
            {
                if native_actions::focus_unlocked(natives, player) {
                    let _ = native_actions::charge_focus(natives, player);
                }
                self.focus_wait = 0.25;
            }
        }
    }

    pub fn infinite_focus(&self) -> bool {
        self.infinite_focus
    }

    pub fn movement_toggles(&self) -> [Option<bool>; 7] {
        [
            Some(self.fast_run),
            Some(self.fast_swim),
            Some(self.no_ragdoll),
            Some(self.unflinchable),
            Some(self.drunk_mode),
            Some(self.auto_clean),
            Some(self.no_slowmo),
        ]
    }

    pub fn relationship_locked(&self) -> bool {
        self.relationship_lock.is_some()
    }

    pub fn karma_locked(&self) -> bool {
        self.karma_lock.is_some()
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

    pub fn poll_wanted(&mut self, player: Option<Player>, dt: f64) -> Option<String> {
        let (target, elapsed) = {
            let check = self.wanted_check.as_mut()?;
            check.elapsed += dt.max(0.0);
            (check.target, check.elapsed)
        };
        let player = player?;
        if elapsed < WANTED_VERIFY {
            return None;
        }
        let level = player.wanted_level();
        if level == Some(i32::from(target)) {
            self.wanted_check = None;
            return Some(if target == 0 {
                "Wanted stars cleared; Wipe Heat clears pursuit and heat together".into()
            } else {
                let star = if target == 1 { "star" } else { "stars" };
                format!("Wanted level set to {target} {star}")
            });
        }
        if elapsed < WANTED_TIMEOUT {
            return None;
        }
        self.wanted_check = None;
        Some(match level {
            Some(actual) => format!("Wanted level stayed at {actual}; requested {target}"),
            None => format!("Could not confirm wanted level {target}"),
        })
    }

    fn set_wanted_level(
        &mut self,
        natives: Natives,
        player: Player,
        level: u8,
    ) -> Result<&'static str, &'static str> {
        if self.never_wanted && level != 0 {
            return Err("Turn off Never Wanted first");
        }
        if self.pursuit_wipe.is_some() {
            return Err("Wait for Wipe Heat to finish");
        }
        if self.wanted_check.is_some() {
            return Err("Wait for the wanted level check to finish");
        }
        if level > 6 {
            return Err("Wanted level must be between 0 and 6");
        }
        let current = player.wanted_level().ok_or("Wanted level unavailable")?;
        if current == i32::from(level) {
            return Ok(if level == 0 {
                "Wanted stars are already clear"
            } else {
                "Requested wanted level is already active"
            });
        }
        if level == 0 || current > i32::from(level) {
            player.clear_wanted_level();
        }
        if level > 0 && !native_actions::set_wanted(natives, player, level) {
            return Err("The game refused to set the wanted level");
        }
        self.wanted_check = Some(WantedCheck {
            target: level,
            elapsed: 0.0,
        });
        Ok(if level == 0 {
            "Clearing wanted level..."
        } else {
            "Setting wanted level..."
        })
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
            Heal => return native_actions::heal_and_refill(natives, player),
            RefillStamina => {
                if !native_actions::refill_stamina(natives, player) {
                    return Err("Stamina refill unavailable");
                }
                "Stamina refilled"
            }
            InfiniteStamina => {
                let flag = native_actions::INFINITE_STAMINA;
                let on = !native_actions::ped_flag(natives, player, flag)
                    .ok_or("Stamina flag unavailable")?;
                if !native_actions::set_ped_flag(natives, player, flag, on) {
                    return Err("The game refused to change infinite stamina");
                }
                if on {
                    "Infinite stamina on"
                } else {
                    "Infinite stamina off"
                }
            }
            RefillFocus => return native_actions::refill_focus(natives, player),
            InfiniteFocus => {
                if !self.infinite_focus && !native_actions::focus_unlocked(natives, player) {
                    return Err("Focus is unavailable or not unlocked");
                }
                self.infinite_focus = !self.infinite_focus;
                self.focus_wait = 0.0;
                if self.infinite_focus {
                    "Infinite Focus on"
                } else {
                    "Infinite Focus off"
                }
            }
            FastRun => {
                let next = !self.fast_run;
                self.fast_run = next;
                if !self.refresh_move(natives, player) {
                    self.fast_run = !next;
                    let _ = self.refresh_move(natives, player);
                    return Err("The game refused to change fast run");
                }
                if next { "Fast run on" } else { "Fast run off" }
            }
            FastSwim => {
                let next = !self.fast_swim;
                self.fast_swim = next;
                if !self.refresh_move(natives, player) {
                    self.fast_swim = !next;
                    let _ = self.refresh_move(natives, player);
                    return Err("The game refused to change fast swim");
                }
                if next {
                    "Fast swim on"
                } else {
                    "Fast swim off"
                }
            }
            NoRagdoll => {
                let next = !self.no_ragdoll;
                self.no_ragdoll = next;
                if !self.refresh_ragdoll(natives, player) {
                    self.no_ragdoll = !next;
                    let _ = self.refresh_ragdoll(natives, player);
                    return Err("The game refused to change ragdoll");
                }
                if next {
                    "No ragdoll on"
                } else {
                    "No ragdoll off"
                }
            }
            Unflinchable => {
                let next = !self.unflinchable;
                self.unflinchable = next;
                if !self.refresh_ragdoll(natives, player)
                    || !self.refresh_unflinchable(natives, player)
                {
                    self.unflinchable = !next;
                    let _ = self.refresh_ragdoll(natives, player);
                    let _ = self.refresh_unflinchable(natives, player);
                    return Err("The game refused to change unflinchable");
                }
                if next {
                    "Unflinchable on"
                } else {
                    "Unflinchable off"
                }
            }
            DrunkMode => {
                let level = native_actions::drunk_level(natives, player);
                let effective = self.drunk_mode || level.is_some_and(|level| level > 0);
                let next = !effective;
                let previous_mode = self.drunk_mode;
                let previous_player = self.drunk_player;
                self.drunk_mode = next;
                if !next && level.is_some_and(|level| level > 0) && self.drunk_player.is_none() {
                    self.drunk_player = Some(player.cells());
                }
                if !self.refresh_drunk(natives, player) {
                    self.drunk_mode = previous_mode;
                    self.drunk_player = previous_player;
                    let _ = self.refresh_drunk(natives, player);
                    return Err("The game refused to change drunk mode");
                }
                if next {
                    "Drunk mode on"
                } else {
                    "Drunk mode off"
                }
            }
            AutoClean => {
                self.auto_clean = !self.auto_clean;
                if self.auto_clean {
                    native_actions::clean_player(natives, player);
                    if let Some(vehicle) = player.vehicle() {
                        vehicle.set_dirt(0.0);
                    }
                }
                if self.auto_clean {
                    "Auto-clean on"
                } else {
                    "Auto-clean off"
                }
            }
            NoSlowMo => {
                self.no_slowmo = !self.no_slowmo;
                if self.no_slowmo
                    && let Some(scale) = native_actions::script_time_scale(natives)
                    && scale < 0.98
                {
                    let _ = native_actions::set_time_scale(natives, 1.0);
                }
                if self.no_slowmo {
                    "No slow-mo cams on"
                } else {
                    "No slow-mo cams off"
                }
            }
            NeverDrown => {
                let water = native_actions::DROWNS_IN_WATER;
                let sinking = native_actions::DROWNS_IN_SINKING_VEHICLE;
                let currently_drowns = native_actions::ped_flag(natives, player, water)
                    .ok_or("Water drowning flag unavailable")?
                    || native_actions::ped_flag(natives, player, sinking)
                        .ok_or("Vehicle drowning flag unavailable")?;
                if !native_actions::set_ped_flag(natives, player, water, !currently_drowns)
                    || !native_actions::set_ped_flag(natives, player, sinking, !currently_drowns)
                {
                    return Err("The game refused to change drowning");
                }
                if currently_drowns {
                    "Never Drown on"
                } else {
                    "Never Drown off"
                }
            }
            ForceRagdoll => {
                if !player.is_on_foot() || player.is_swimming() {
                    return Err("Stand on foot on dry ground");
                }
                if !native_actions::force_ragdoll(natives, player) {
                    return Err("The game refused the ragdoll request");
                }
                "Ragdoll requested"
            }
            Unstick => {
                if !player.is_on_foot() || player.is_swimming() {
                    return Err("Stand on foot on dry ground");
                }
                if !native_actions::unstick(natives, player) {
                    return Err("Could not reset the player's tasks");
                }
                "Player tasks reset"
            }
            SetWanted(level) => return self.set_wanted_level(natives, player, level),
            PlaceWaypoint(pos) => {
                if !waypoints::set(natives, pos) {
                    return Err("Could not place a waypoint");
                }
                "Map waypoint placed"
            }
            ClearWaypoint => {
                if !waypoints::clear(natives) {
                    return Err("Could not clear the waypoint");
                }
                "Map waypoint cleared"
            }
            ClearWanted => return self.set_wanted_level(natives, player, 0),
            WipeHeat => {
                heat::require_supported_title(host)?;
                if self.pursuit_wipe.is_some() {
                    return Err("A heat wipe is already running");
                }
                if self.wanted_check.is_some() {
                    return Err("Wait for the wanted level check to finish");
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
            ReadAttributes => {
                let ranks = stock_stats::attribute_ranks(natives, player)?;
                host.toast(&stock_stats::format_attributes(&ranks), 5000);
                "Attribute ranks read"
            }
            MaxAttributes => {
                let changed = stock_stats::max_attributes(natives, player)?;
                host.toast(&format!("Raised {changed} attribute ranks"), 3500);
                "Attributes raised"
            }
            ResetAttributes => {
                stock_stats::reset_attributes(natives, player)?;
                "Attribute ranks reset"
            }
            RefreshCash => {
                let message = if let Ok(balances) = cash::balances(host) {
                    format!(
                        "Pocket ${} | BuckMe ${} | Stash ${}",
                        balances.pocket, balances.buckme, balances.stash
                    )
                } else {
                    stock_stats::format_cash(&stock_stats::cash(natives, player)?)
                };
                host.toast(&message, 5000);
                "Cash and BuckMe refreshed"
            }
            AddPocket(amount) => {
                let paid = cash::add_wallet(host, amount)?;
                host.toast(&format!("Pocket cash payment submitted: ${paid}"), 4000);
                "Pocket cash payment submitted"
            }
            RemovePocket(amount) => {
                cash::remove(host, Bucket::Wallet, amount)?;
                "Pocket cash removed"
            }
            ZeroPocket => {
                cash::zero(host, Bucket::Wallet)?;
                "Pocket cash zeroed"
            }
            AddBuckMe(amount) => {
                let paid = cash::add_bank(host, amount)?;
                host.toast(&format!("BuckMe deposit submitted: ${paid}"), 4000);
                "BuckMe deposit submitted"
            }
            RemoveBuckMe(amount) => {
                cash::remove(host, Bucket::Bank, amount)?;
                "BuckMe reduced"
            }
            ZeroBuckMe => {
                cash::zero(host, Bucket::Bank)?;
                "BuckMe zeroed"
            }
            ReadRelationship => {
                let points = relationship::read(host, natives)?;
                host.toast(&format!("Relationship {points}"), 3000);
                "Relationship read"
            }
            SetRelationship(points) => {
                relationship::set(host, natives, points)?;
                if self.relationship_lock.is_some() {
                    self.relationship_lock = Some(points);
                }
                "Relationship set"
            }
            ToggleRelationshipLock => {
                if self.relationship_lock.take().is_some() {
                    self.relationship_clock = 0.0;
                    "Relationship lock off"
                } else {
                    let points = relationship::read(host, natives)?;
                    relationship::set(host, natives, points)?;
                    self.relationship_lock = Some(points);
                    self.relationship_clock = 1.0;
                    "Relationship locked"
                }
            }
            ReadKarma => {
                let profile = karma::read(natives, player)?;
                host.toast(
                    &format!("Criminal profile: {}", karma::describe(&profile)),
                    3000,
                );
                "Criminal profile read"
            }
            SetKarmaTier(tier) => {
                let profile = karma::set_tier(natives, player, tier)?;
                if self.karma_lock.is_some() {
                    self.karma_lock = Some(karma::lock(profile));
                }
                host.toast(
                    &format!("Criminal profile: {}", karma::describe(&profile)),
                    2500,
                );
                "Criminal profile set"
            }
            ClearIrredeemable => {
                let profile = karma::clear_irredeemable(natives, player)?;
                if self.karma_lock.is_some() {
                    self.karma_lock = Some(karma::lock(profile));
                }
                host.toast(
                    &format!("Criminal profile: {}", karma::describe(&profile)),
                    2500,
                );
                "Irredeemable cleared"
            }
            ToggleKarmaLock => {
                if self.karma_lock.take().is_some() {
                    self.karma_clock = 0.0;
                    "Criminal profile unlocked"
                } else {
                    let profile = karma::read(natives, player)?;
                    self.karma_lock = Some(karma::lock(profile));
                    self.karma_clock = 1.0;
                    "Criminal profile locked"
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
