use pengvin_kit::pengvin_mod::{
    hooks::Natives,
    input::{PAD_A, VK_LSHIFT, VK_RSHIFT, VK_SHIFT},
};
use pengvin_kit::prelude::*;

use crate::cash::{self, Bucket};
use crate::heat;
use crate::karma;
use crate::native_actions::{self, TrackerCheck};
use crate::stock_stats::MetabolismReset;
use crate::{relationship, stock_stats, travel, waypoints};
use std::path::Path;

const WANTED_VERIFY: f64 = 0.25;
const WANTED_TIMEOUT: f64 = 1.5;
const IS_ENTITY_IN_AIR: u64 = 0xB68D_FF49_7791_C813;
const IS_PED_FALLING: u64 = 0x0E3B_205C_046D_5EFD;
const IS_PED_JUMPING: u64 = 0xFF5F_4068_3125_43A6;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const IS_PED_CLIMBING: u64 = 0xB740_19DC_AC17_34B0;
const IS_PED_VAULTING: u64 = 0x0A8C_F4A1_EE83_8F2E;
const IS_PED_DIVING: u64 = 0x9010_64EE_AAD8_47DB;
const IS_PED_SWIMMING_UNDER_WATER: u64 = 0xAC66_D0CB_3FDB_7965;
const IS_PED_GETTING_UP: u64 = 0x0D0F_F113_D58B_1E2A;
const IS_PED_SPRINTING: u64 = 0xD3F0_3E97_A81B_A832;
const IS_PED_RUNNING: u64 = 0xE890_D75D_3AD7_9003;
const IS_PED_WALKING: u64 = 0xD464_F8E5_21B3_E7B4;
const BUFF_DURATION: f64 = 60.0;

#[derive(Clone, Copy)]
enum WantedGoal {
    Level(u8),
    Wipe(Player),
}

struct WantedCheck {
    goal: WantedGoal,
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
    UnlimitedBreath,
    Unstick,
    ForceRagdoll,
    UseScenario,
    FixWorldPrompts,
    ClearFatigue,
    FreshFace,
    QuickHeal,
    AllBuffs,
    DisableHunger,
    InfiniteCores,
    InfiniteCore(stock_stats::Core),
    RefillAllCores,
    ClearWanted,
    SetWanted(u8),
    PlaceWaypoint(Vec3),
    ClearWaypoint,
    TeleportForward,
    ExactTravel(Vec3),
    ReturnBeforeTeleport,
    CopyCoordinates,
    WipeHeat,
    GodMode(Option<bool>),
    NeverWanted(Option<bool>),
    RepairAndClean,
    StealNearestCar,
    SetLicensePlate([u8; 8]),
    RefuelVehicle,
    EngineOn,
    EngineOff,
    RemoveTracker,
    BulletproofTires,
    LockDoors,
    FlipUpright,
    Invisibility,
    FreezeClock,
    SetDensity(crate::world_ops::Density, f32),
    ResetDensity,
    PauseTrainer,
    ToggleBulletTime,
    RestartCheckpoint,
    ApplyPhysique(usize),
    ApplyOfficialPhysique(usize),
    ResetPhysique,
    ResetHistory(karma::Target),
    EquipWeapon(u32),
    GrantWeapon(u32),
    RefillAllAmmo,
    CleanActiveWeapon,
    CycleWeaponAmmo,
    GranularBalance,
    SetAttachment(u32, bool),
    SaveLoadout([u8; 64]),
    ApplyLoadout(usize),
    DeleteLoadout(usize),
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
    ReadKarma(karma::Target),
    SetKarmaTier(karma::Target, i32),
    SetKarmaScore(karma::Target, f32),
    ClearIrredeemable(karma::Target),
    ToggleKarmaLock(karma::Target),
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

type UnflinchableState = ([u64; 2], Vec<(u32, bool)>);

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
    disable_hunger: bool,
    buffs: Option<(f64, [u64; 2])>,
    bullet_time: bool,
    infinite_cores: bool,
    individual_cores: [bool; 2],
    effect_clock: f64,
    move_player: Option<[u64; 2]>,
    run_integral: f32,
    run_ramp: f32,
    run_ground_speed: f32,
    run_since_push: f32,
    ragdoll_player: Option<[u64; 2]>,
    unflinchable_player: Option<UnflinchableState>,
    drunk_player: Option<[u64; 2]>,
    relationship_lock: Option<i32>,
    relationship_clock: f64,
    karma_lock: Vec<karma::Lock>,
    karma_clock: f64,
    tracker_checks: Vec<TrackerCheck>,
    travel: Option<(ActionSource, travel::Travel)>,
    travel_return: travel::ReturnLatch,
    wanted_check: Option<WantedCheck>,
    cash_pending: Option<cash::Pending>,
    notice: Option<String>,
    paused: bool,
    physique: crate::body::Physique,
    world: crate::world_ops::WorldOps,
}

impl Trainer {
    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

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
            || self.disable_hunger
            || self.buffs.is_some()
            || self.bullet_time
            || self.infinite_cores
            || self.individual_cores.contains(&true)
            || self.relationship_lock.is_some()
            || !self.karma_lock.is_empty()
            || !self.tracker_checks.is_empty()
            || self.travel.is_some()
            || self.wanted_check.is_some()
            || self.cash_pending.is_some()
            || self.paused
            || self.world.active()
    }

    pub(crate) fn poll_cash(&mut self, host: Host, ready: bool) -> Option<String> {
        if !ready {
            return self
                .cash_pending
                .take()
                .map(|_| "Cash confirmation cancelled: story mode not ready".into());
        }
        let result = self.cash_pending.as_mut()?.tick(host)?;
        self.cash_pending = None;
        Some(result.unwrap_or_else(str::to_owned))
    }

    fn edit_cash(
        &mut self,
        host: Host,
        bucket: Bucket,
        edit: cash::Edit,
    ) -> Result<&'static str, &'static str> {
        if self.cash_pending.is_some() {
            return Err("Wait for the pending cash transaction");
        }
        match cash::begin(host, bucket, edit)? {
            cash::Start::Pending(pending) => {
                self.cash_pending = Some(pending);
                Ok("Waiting for the game to update the balance...")
            }
            cash::Start::Finished(message) => {
                self.notice = Some(message);
                Ok("Balance checked")
            }
        }
    }

    pub fn paused(&self) -> bool {
        self.paused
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

    fn reset_run_controller(&mut self) {
        self.run_integral = 0.0;
        self.run_ramp = 0.0;
        self.run_ground_speed = 0.0;
        self.run_since_push = 99.0;
    }

    fn clear_move_override(&mut self, natives: Natives, player: Player) {
        if let Some(old) = self.move_player.take() {
            let _ = if old == player.cells() {
                native_actions::clear_move_rate(natives, player)
            } else {
                native_actions::clear_move_rate_cells(natives, old)
            };
        }
    }

    pub(crate) fn boost_swim(&self, host: Host, natives: Natives, player: Player) {
        let input = host.input();
        if self.paused || !self.fast_swim || !input.window_focused() {
            return;
        }
        let keyboard = input.is_key_down(b'W')
            && [VK_SHIFT, VK_LSHIFT, VK_RSHIFT]
                .into_iter()
                .any(|key| input.is_key_down(key));
        if !keyboard
            && !input
                .pad_state(0)
                .is_some_and(|pad| pad.left_y > 0.25 && pad.buttons & PAD_A != 0)
        {
            return;
        }
        // Unlike the upstream sea-level cutoff, these flags also work in elevated water.
        if !(player.is_swimming()
            || native_actions::query_bool(natives, player, IS_PED_SWIMMING_UNDER_WATER)
                == Some(true))
            || player.vehicle().is_some()
        {
            return;
        }
        if let Some(dir) = native_actions::camera_forward(natives)
            .or_else(|| native_actions::forward_vector(natives, player))
        {
            let _ = native_actions::set_velocity_override(
                natives,
                player,
                Vec3::new(dir.x * 13.5, dir.y * 13.5, dir.z * 7.0),
            );
        }
    }

    fn refresh_run(&mut self, natives: Natives, player: Player, dt: f64) {
        let cells = player.cells();
        if self.move_player.is_some_and(|old| old != cells) {
            self.clear_move_override(natives, player);
            self.reset_run_controller();
        }
        if !player.is_on_foot() || player.is_swimming() {
            self.clear_move_override(natives, player);
            self.reset_run_controller();
            return;
        }
        self.move_player = Some(cells);
        // The override is clamped at 1.15 by the title; it only adds leg animation speed.
        let _ = native_actions::set_move_rate(natives, player, 1.15);
        let dt = dt.clamp(0.0, 0.1) as f32;
        let flag = |native| native_actions::query_bool(natives, player, native).unwrap_or(false);
        let Some(v) = native_actions::speed_vector(natives, player) else {
            self.reset_run_controller();
            return;
        };
        let hs = (v.x * v.x + v.y * v.y).sqrt();
        let air = flag(IS_ENTITY_IN_AIR) || flag(IS_PED_FALLING) || flag(IS_PED_JUMPING);
        self.run_since_push += dt;
        if air
            || flag(IS_PED_RAGDOLL)
            || flag(IS_PED_CLIMBING)
            || flag(IS_PED_VAULTING)
            || flag(IS_PED_DIVING)
            || flag(IS_PED_GETTING_UP)
        {
            self.run_integral = 0.0;
            self.run_ramp = 0.0;
            if air && self.run_since_push < 0.6 && hs > self.run_ground_speed + 0.5 && hs > 0.1 {
                let scale = self.run_ground_speed / hs;
                let _ = native_actions::set_velocity_override(
                    natives,
                    player,
                    Vec3::new(v.x * scale, v.y * scale, v.z),
                );
            }
            return;
        }
        self.run_ground_speed = hs;
        let base = if flag(IS_PED_SPRINTING) {
            7.0
        } else if flag(IS_PED_RUNNING) {
            4.5
        } else if flag(IS_PED_WALKING) {
            1.6
        } else if hs > 6.0 {
            7.0
        } else if hs > 3.5 {
            4.5
        } else if hs > 0.5 {
            1.6
        } else {
            0.0
        };
        if base <= 0.0 || hs < 0.5 * base {
            self.run_integral = 0.0;
            self.run_ramp = 0.0;
            return;
        }
        let target = base * 1.5;
        self.run_ground_speed = hs.min(target);
        let feed_forward = (target - base) / 0.8;
        self.run_integral =
            (self.run_integral + 2.5 * (target - hs) * dt / 0.8).clamp(-feed_forward, 70.0);
        self.run_ramp = (self.run_ramp + dt / 0.3).min(1.0);
        let force = ((feed_forward + self.run_integral) * self.run_ramp).clamp(0.0, 70.0);
        if force <= 0.0 {
            return;
        }
        let Some(forward) = native_actions::forward_vector(natives, player) else {
            return;
        };
        let local_x = (v.x * forward.y - v.y * forward.x) / hs;
        let local_y = (v.x * forward.x + v.y * forward.y) / hs;
        if native_actions::apply_relative_force(
            natives,
            player,
            Vec3::new(local_x * force, local_y * force, 0.0),
        ) {
            self.run_since_push = 0.0;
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
            native_actions::apply_unflinchable_cells(natives, cells, true)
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

    fn refresh_buffs(&mut self, natives: Natives, player: Player) -> bool {
        let Some((remaining, cells)) = self.buffs else {
            return true;
        };
        if cells == player.cells() {
            return true;
        }
        if native_actions::entity_exists_cells(natives, cells) == Some(true) {
            let _ = native_actions::set_all_buff_cells(natives, cells, false);
        }
        if native_actions::set_all_buffs(natives, player, true) {
            self.buffs = Some((remaining, player.cells()));
            true
        } else {
            self.buffs = None;
            false
        }
    }

    fn refresh_effects(&mut self, host: Host, natives: Natives, player: Player) {
        self.refresh_ragdoll(natives, player);
        self.refresh_unflinchable(natives, player);
        self.refresh_drunk(natives, player);
        let _ = self.refresh_buffs(natives, player);
        if self.disable_hunger {
            let _ = stock_stats::disable_hunger_tiredness(
                host,
                natives,
                player,
                MetabolismReset::TimersOnly,
            );
        }
        if self.infinite_cores {
            let _ = stock_stats::replenish_all_cores(
                host,
                natives,
                player,
                MetabolismReset::TimersOnly,
            );
        } else {
            for core in [stock_stats::Core::Armor, stock_stats::Core::Survival] {
                if self.individual_cores[core as usize]
                    && (!matches!(core, stock_stats::Core::Survival) || !self.disable_hunger)
                {
                    let _ = stock_stats::replenish_core(host, player, core);
                }
            }
        }
        if self.auto_clean {
            native_actions::clean_player(natives, player);
            if let Some(vehicle) = player.vehicle() {
                vehicle.set_dirt(0.0);
            }
        }
        if self.no_slowmo
            && let Some(scale) = native_actions::script_time_scale(natives)
            && scale < 0.98
        {
            let _ = native_actions::set_time_scale(natives, 1.0);
        }
    }

    pub fn shutdown(&mut self, host: Host) {
        self.release_player_effects(host);
        self.karma_lock.clear();
        let _ = self.world.shutdown(host);
    }

    pub fn tick_world(&mut self, host: Host, player: Option<Player>) -> Result<(), &'static str> {
        self.world.tick(host, player, self.paused)
    }

    fn release_player_effects(&mut self, host: Host) {
        let natives = host.natives();
        if !natives.on_script_thread() {
            return;
        }
        let exists = |cells| native_actions::entity_exists_cells(natives, cells) == Some(true);
        self.protect(None);
        if let Some(old) = self.move_player.take().filter(|&old| exists(old)) {
            let _ = native_actions::clear_move_rate_cells(natives, old);
        }
        if let Some(old) = self.ragdoll_player.take().filter(|&old| exists(old)) {
            let _ = native_actions::set_ragdoll_cells(natives, old, true);
        }
        if let Some((old, flags)) = self
            .unflinchable_player
            .take()
            .filter(|(old, _)| exists(*old))
        {
            let _ = native_actions::restore_ped_flags_cells(natives, old, &flags);
        }
        if let Some(old) = self.drunk_player.take().filter(|&old| exists(old)) {
            let _ = native_actions::set_drunk_cells(natives, old, false);
        }
        if let Some((_, old)) = self.buffs.take().filter(|(_, old)| exists(*old)) {
            let _ = native_actions::set_all_buff_cells(natives, old, false);
        }
        if self.bullet_time {
            let _ = native_actions::set_time_scale(natives, 1.0);
            self.bullet_time = false;
        }
    }

    pub fn maintain(&mut self, host: Host, natives: Natives, player: Option<Player>, dt: f64) {
        if self.paused {
            return;
        }
        self.protect(player.filter(|_| self.god_mode).map(|player| **player));
        if self.never_wanted
            && let Some(player) = player
            && player.wanted_level().is_some_and(|stars| stars > 0)
        {
            player.clear_wanted_level();
        }
        if let Some((remaining, cells)) = self.buffs {
            let next = remaining - dt.max(0.0);
            if next <= 0.0 {
                self.buffs = None;
                if native_actions::entity_exists_cells(natives, cells) == Some(true) {
                    let _ = native_actions::set_all_buff_cells(natives, cells, false);
                }
            } else {
                self.buffs = Some((next, cells));
            }
        }
        if let Some(player) = player {
            self.effect_clock += dt.max(0.0);
            if self.effect_clock >= 0.25 {
                self.effect_clock = 0.0;
                self.refresh_effects(host, natives, player);
            }
            if self.fast_run {
                self.refresh_run(natives, player, dt);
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
        if !self.karma_lock.is_empty() {
            self.karma_clock -= dt.max(0.0);
            if self.karma_clock <= 0.0 {
                for lock in &self.karma_lock {
                    let _ = karma::restore(natives, *lock);
                }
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

    pub fn disable_hunger(&self) -> bool {
        self.disable_hunger
    }

    pub fn bullet_time(&self) -> bool {
        self.bullet_time
    }

    pub fn infinite_cores(&self) -> bool {
        self.infinite_cores
    }

    pub fn individual_cores(&self) -> [bool; 2] {
        self.individual_cores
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

    fn update_karma_locks(&mut self, profiles: &[karma::Profile]) {
        if self.karma_lock.is_empty() {
            return;
        }
        for profile in profiles {
            let lock = karma::lock(*profile);
            if let Some(existing) = self
                .karma_lock
                .iter_mut()
                .find(|lock| lock.key == profile.key)
            {
                *existing = lock;
            } else {
                self.karma_lock.push(lock);
            }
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
        let result = (
            *source,
            travel.poll(natives, game, player, dt, &mut self.travel_return)?,
        );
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
        let (goal, elapsed) = {
            let check = self.wanted_check.as_mut()?;
            check.elapsed += dt.max(0.0);
            (check.goal, check.elapsed)
        };
        if let WantedGoal::Wipe(original) = goal
            && player != Some(original)
        {
            self.wanted_check = None;
            return Some("Heat and bounty wiped; player changed before wanted check".into());
        }
        let player = player?;
        if elapsed < WANTED_VERIFY {
            return None;
        }
        let level = player.wanted_level();
        let target = match goal {
            WantedGoal::Level(target) => target,
            WantedGoal::Wipe(_) => {
                if level != Some(0) && elapsed < WANTED_TIMEOUT {
                    return None;
                }
                self.wanted_check = None;
                return Some(
                    match level {
                        Some(0) => "Pursuit, player heat and global bounty cleared",
                        Some(_) => "Heat and bounty wiped; wanted stars remain or returned",
                        None => "Heat and bounty wiped; could not confirm wanted level",
                    }
                    .into(),
                );
            }
        };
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
            goal: WantedGoal::Level(level),
            elapsed: 0.0,
        });
        Ok(if level == 0 {
            "Clearing wanted level..."
        } else {
            "Setting wanted level..."
        })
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
            QuickHeal => return native_actions::heal_and_refill(natives, player),
            ClearFatigue | FreshFace => {
                let fresh_face = matches!(action, FreshFace);
                stock_stats::clear_fatigue(host, natives, player, fresh_face)?;
                if fresh_face {
                    native_actions::clean_player(natives, player);
                    "Fresh Face applied"
                } else {
                    "Fatigue cleared"
                }
            }
            AllBuffs => {
                if !native_actions::set_all_buffs(natives, player, true) {
                    return Err("The game refused to apply the buffs");
                }
                self.buffs = Some((BUFF_DURATION, player.cells()));
                self.notice = Some(format!("All buffs active for {:.0}s", BUFF_DURATION));
                "All buffs active"
            }
            DisableHunger => {
                if self.disable_hunger {
                    self.disable_hunger = false;
                    "Disable hunger and tiredness off"
                } else {
                    stock_stats::disable_hunger_tiredness(
                        host,
                        natives,
                        player,
                        MetabolismReset::Full,
                    )?;
                    self.disable_hunger = true;
                    "Disable hunger and tiredness on"
                }
            }
            InfiniteCores => {
                if self.infinite_cores {
                    self.infinite_cores = false;
                    "Infinite Cores off"
                } else {
                    stock_stats::replenish_all_cores(host, natives, player, MetabolismReset::Full)?;
                    self.infinite_cores = true;
                    "Infinite Cores on"
                }
            }
            InfiniteCore(core) => {
                let enabled = &mut self.individual_cores[core as usize];
                if !*enabled {
                    stock_stats::replenish_core(host, player, core)?;
                }
                *enabled = !*enabled;
                match (core, *enabled) {
                    (stock_stats::Core::Armor, true) => "Infinite Armor on",
                    (stock_stats::Core::Armor, false) => "Infinite Armor off",
                    (stock_stats::Core::Survival, true) => "Infinite Survival Core on",
                    (stock_stats::Core::Survival, false) => "Infinite Survival Core off",
                }
            }
            ApplyPhysique(index) => {
                self.physique.apply_preset(host, player, index)?;
                "Physique preset applied"
            }
            ApplyOfficialPhysique(index) => {
                self.physique.apply_official_preset(host, player, index)?;
                "Physique preset applied"
            }
            ResetPhysique => {
                self.physique.reset(host, player)?;
                "Body reset"
            }
            ResetHistory(target) => {
                let count = karma::reset_history(host, target)?;
                self.notice = Some(format!("Reset {count} criminal-record history counters"));
                "Criminal-record history reset"
            }
            SetDensity(kind, value) => {
                self.world.set_density(host, kind, value)?;
                "Population density applied"
            }
            ResetDensity => {
                self.world.reset_density(host)?;
                "Population density reset"
            }
            PauseTrainer => {
                self.paused = !self.paused;
                if self.paused {
                    self.release_player_effects(host);
                    "Recurring trainer effects paused"
                } else {
                    "Recurring trainer effects resumed"
                }
            }
            RestartCheckpoint => {
                crate::world_ops::restart_checkpoint(host)?;
                "Checkpoint restart requested"
            }
            RefillAllCores => {
                stock_stats::replenish_all_cores(host, natives, player, MetabolismReset::Full)?;
                "All cores refilled"
            }
            StealNearestCar => {
                crate::vehicle_ops::steal_nearest_car(host, natives, player)?;
                "Stole nearest vehicle"
            }
            SetLicensePlate(plate) => crate::vehicle_ops::set_plate_text(host, player, plate)?,
            RefuelVehicle => {
                crate::vehicle_ops::refuel(host, player)?;
                "Vehicle refueled"
            }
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
                self.fast_run = !self.fast_run;
                self.reset_run_controller();
                if self.fast_run {
                    self.refresh_run(natives, player, 0.0);
                    "Fast run on"
                } else {
                    self.clear_move_override(natives, player);
                    "Fast run off"
                }
            }
            FastSwim => {
                self.fast_swim = !self.fast_swim;
                if self.fast_swim {
                    "Fast swim on: hold Shift + W or stick forward + A"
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
            UnlimitedBreath => {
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
                    "Unlimited Breath on"
                } else {
                    "Unlimited Breath off"
                }
            }
            UseScenario => {
                if !native_actions::use_scenario(natives, player) {
                    return Err("No usable scenario nearby (stand on dry ground and retry)");
                }
                "Using nearest scenario"
            }
            FixWorldPrompts => {
                let reset_density = self.world.density(crate::world_ops::Density::Peds) < 0.05;
                if reset_density && self.paused {
                    return Err("Resume trainer effects before resetting population density");
                }
                crate::prompts::fix(host, player)?;
                if reset_density {
                    self.world
                        .set_density(host, crate::world_ops::Density::Peds, 1.0)?;
                }
                "Interaction prompts reset"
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
                if self.wanted_check.is_some() {
                    return Err("Wait for the wanted level check to finish");
                }
                heat::wipe(host, player)?;
                self.wanted_check = Some(WantedCheck {
                    goal: WantedGoal::Wipe(player),
                    elapsed: 0.0,
                });
                "Heat and bounty wiped; checking wanted stars..."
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
            RepairAndClean => {
                let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
                vehicle.repair();
                vehicle.set_dirt(0.0);
                "Vehicle repaired and cleaned"
            }
            EngineOn | EngineOff => {
                let vehicle = player.vehicle().ok_or("Get in a vehicle first")?;
                let on = matches!(action, EngineOn);
                vehicle.set_engine_on(on);
                if on {
                    "Engine started"
                } else {
                    "Engine stopped"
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
                self.notice = Some(stock_stats::format_attributes(&ranks));
                "Attribute ranks read"
            }
            MaxAttributes => {
                let changed = stock_stats::max_attributes(natives, player)?;
                self.notice = Some(format!("Raised {changed} attribute ranks"));
                "Attributes raised"
            }
            ResetAttributes => {
                stock_stats::reset_attributes(natives, player)?;
                "Attribute ranks reset"
            }
            RefreshCash => {
                let (pocket, buckme) = if let Ok(balances) = cash::balances(host) {
                    (balances.pocket, balances.buckme)
                } else {
                    let balances = stock_stats::cash(natives, player)?;
                    (balances.pocket, balances.buckme)
                };
                self.notice = Some(format!("Pocket ${pocket} | BuckMe ${buckme}"));
                "Balances refreshed"
            }
            AddPocket(amount) => {
                return self.edit_cash(host, Bucket::Wallet, cash::Edit::Add(amount));
            }
            RemovePocket(amount) => {
                return self.edit_cash(host, Bucket::Wallet, cash::Edit::Remove(amount));
            }
            ZeroPocket => return self.edit_cash(host, Bucket::Wallet, cash::Edit::Zero),
            AddBuckMe(amount) => {
                return self.edit_cash(host, Bucket::Bank, cash::Edit::Add(amount));
            }
            RemoveBuckMe(amount) => {
                return self.edit_cash(host, Bucket::Bank, cash::Edit::Remove(amount));
            }
            ZeroBuckMe => return self.edit_cash(host, Bucket::Bank, cash::Edit::Zero),
            ReadRelationship => {
                let points = relationship::read(host, natives)?;
                self.notice = Some(format!("Relationship {points}"));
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
            ReadKarma(target) => {
                let profiles = karma::read_target(natives, target)?;
                self.notice = Some(karma::describe_target(target, &profiles));
                "Criminal profile read"
            }
            SetKarmaTier(target, tier) => {
                let profiles = karma::set_tier_target(natives, target, tier)?;
                self.update_karma_locks(&profiles);
                self.notice = Some(karma::describe_target(target, &profiles));
                "Criminal profile set"
            }
            SetKarmaScore(target, score) => {
                let profiles = karma::set_score_target(natives, target, score)?;
                self.update_karma_locks(&profiles);
                self.notice = Some(karma::describe_target(target, &profiles));
                "Karma score set"
            }
            ClearIrredeemable(target) => {
                let profiles = karma::clear_target(natives, target)?;
                self.update_karma_locks(&profiles);
                self.notice = Some(karma::describe_target(target, &profiles));
                "Irredeemable cleared"
            }
            ToggleKarmaLock(target) => {
                if !self.karma_lock.is_empty() {
                    self.karma_lock.clear();
                    self.karma_clock = 0.0;
                    "Criminal profile unlocked"
                } else {
                    let profiles = karma::read_target(natives, target)?;
                    self.karma_lock = profiles
                        .iter()
                        .map(|profile| karma::lock(*profile))
                        .collect();
                    self.karma_clock = 1.0;
                    self.notice = Some(karma::describe_target(target, &profiles));
                    "Criminal profile locked"
                }
            }
            EquipWeapon(hash) => {
                crate::weapon_ops::equip(host, player, hash)?;
                "Weapon equipped"
            }
            GrantWeapon(hash) => {
                crate::weapon_ops::grant(host, player, hash)?;
                "Weapon granted"
            }
            RefillAllAmmo => {
                let count = crate::weapon_ops::refill_all(host, player)?;
                self.notice = Some(format!("Refilled ammunition for {count} weapons"));
                "Ammunition refilled"
            }
            CleanActiveWeapon => {
                crate::weapon_ops::clean_active(host, player)?;
                "Drawn weapon cleaned"
            }
            CycleWeaponAmmo => {
                crate::weapon_ops::cycle_ammo(host, player)?;
                "Ammo variant change queued"
            }
            GranularBalance => {
                let count = crate::weapon_ops::balanced(host, player)?;
                self.notice = Some(format!("Applied balanced loadout with {count} weapons"));
                "Balanced loadout submitted"
            }
            SetAttachment(hash, remove) => {
                crate::weapon_ops::set_attachment(host, player, hash, remove)?;
                if remove {
                    "Attachment removed"
                } else {
                    "Attachment equipped"
                }
            }
            SaveLoadout(name) => {
                let name = std::str::from_utf8(&name)
                    .unwrap_or("")
                    .trim_end_matches('\0')
                    .trim();
                let dir = Path::new(host.data_dir()).join("Weapons");
                let count = crate::weapon_ops::save_loadout(host, player, &dir, name)?;
                self.notice = Some(format!("Saved loadout '{name}' with {count} weapons"));
                "Loadout saved"
            }
            ApplyLoadout(index) => {
                let dir = Path::new(host.data_dir()).join("Weapons");
                let names = crate::weapon_ops::list_loadouts(&dir)?;
                let name = names.get(index).ok_or("Loadout no longer exists")?;
                crate::weapon_ops::apply_loadout(host, player, &dir, name)?;
                self.notice = Some(format!("Applying loadout '{name}'"));
                "Loadout queued"
            }
            DeleteLoadout(index) => {
                let dir = Path::new(host.data_dir()).join("Weapons");
                let names = crate::weapon_ops::list_loadouts(&dir)?;
                let name = names.get(index).ok_or("Loadout no longer exists")?;
                crate::weapon_ops::delete_loadout(&dir, name)?;
                self.notice = Some(format!("Deleted loadout '{name}'"));
                "Loadout deleted"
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
            ToggleBulletTime => {
                let current = native_actions::script_time_scale(natives).unwrap_or(1.0);
                let next = (current - 1.0).abs() < 0.05;
                let speed = if next { 0.35 } else { 1.0 };
                if !native_actions::set_time_scale(natives, speed) {
                    return Err("Time scale native unavailable");
                }
                self.bullet_time = next;
                if next {
                    "Bullet time on"
                } else {
                    "Bullet time off"
                }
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
                let (pos, heading) = if let Some(vehicle) = player.vehicle() {
                    let pos = vehicle.position().ok_or("Vehicle position unavailable")?;
                    let heading = vehicle
                        .heading()
                        .filter(|angle| angle.is_finite())
                        .ok_or("Vehicle heading unavailable")?;
                    (pos, heading)
                } else {
                    if player.is_swimming() {
                        return Err("Stand on dry ground or get in a vehicle");
                    }
                    let pos = player.position().ok_or("Player position unavailable")?;
                    let heading = player
                        .heading()
                        .filter(|angle| angle.is_finite())
                        .ok_or("Player heading unavailable")?;
                    (pos, heading)
                };
                self.location = Some((pos, heading));
                "Location saved for this session"
            }
            ReturnBeforeTeleport => {
                if self.travel.is_some() {
                    return Err("Wait for the current teleport to finish");
                }
                self.travel_return.return_to_origin(natives, player)?;
                "Returned to before the teleport"
            }
            CopyCoordinates => {
                let position = if let Some(vehicle) = player.vehicle() {
                    vehicle.position()
                } else {
                    player.position()
                }
                .ok_or("Position unavailable")?;
                crate::copy_coordinates(&travel::format_coordinates(position))?;
                "Coordinates copied"
            }
            TeleportForward => {
                const STEP: f32 = 5.0;
                const LIFT: f32 = 0.35;
                if self.travel.is_some() {
                    return Err("Wait for the current teleport to finish");
                }
                let vehicle = player.vehicle().filter(|vehicle| vehicle.exists());
                let entity = vehicle.as_deref().unwrap_or(&player);
                let at = entity.position().ok_or("Position unavailable")?;
                let (fx, fy) = entity
                    .forward()
                    .map(|dir| (dir.x, dir.y))
                    .filter(|(x, y)| x.hypot(*y) > 0.05)
                    .map(|(x, y)| {
                        let len = x.hypot(y);
                        (x / len, y / len)
                    })
                    .or_else(|| {
                        entity.heading().map(|heading| {
                            let (sin, cos) = heading.sin_cos();
                            (-sin, cos)
                        })
                    })
                    .ok_or("Facing direction unavailable")?;
                let target = Vec3::new(at.x + fx * STEP, at.y + fy * STEP, at.z + LIFT);
                travel::Travel::begin(
                    natives,
                    game,
                    player,
                    target,
                    None,
                    travel::Mode::Exact,
                    &mut self.travel_return,
                )?;
                "Teleported 5 m forward"
            }
            Waypoint | ReturnToLocation | Travel(_) | ExactTravel(_) => {
                use travel::Mode;
                let mode_for = |at: Vec3| {
                    if at.z > 1.5 {
                        Mode::PreferLocalFloor
                    } else {
                        Mode::Ground
                    }
                };
                let (at, heading, mode) = match action {
                    // A map waypoint's Z is not the ground height. Resolve ground from the
                    // destination's streamed collision even when the waypoint Z is nonzero.
                    Waypoint => (
                        game.waypoint().ok_or("Set a waypoint first")?,
                        None,
                        Mode::Ground,
                    ),
                    // Landmarks and map pins use z=0 and resolve ground; saved locations and
                    // skydive landmarks carry an explicit height and keep it.
                    Travel(at) => (at, None, mode_for(at)),
                    ExactTravel(at) => (at, None, Mode::Exact),
                    _ => {
                        let (at, heading) = self.location.ok_or("Save a location first")?;
                        (at, Some(heading), mode_for(at))
                    }
                };
                if self.travel.is_some() {
                    return Err("Wait for the current teleport to finish");
                }
                self.travel = travel::Travel::begin(
                    natives,
                    game,
                    player,
                    at,
                    heading,
                    mode,
                    &mut self.travel_return,
                )?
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Menyoo;
    use pengvin_test::{PLAYER, Title};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    const SET_INVINCIBLE: &str = "ENTITY::SET_ENTITY_INVINCIBLE";
    const EXISTS: &str = "ENTITY::DOES_ENTITY_EXIST";

    #[test]
    fn script_thread_teardown_releases_only_live_god_mode_target() {
        for alive in [true, false] {
            let title = Title::start::<Menyoo>();
            title.run(|| {
                let host = title.host();
                let game = host.game();
                let player = game.player().unwrap();
                let mut trainer = Trainer::default();
                trainer
                    .run(
                        host,
                        game,
                        player,
                        Action::GodMode(Some(true)),
                        ActionSource::Menu,
                    )
                    .unwrap();
                trainer.maintain(host, host.natives(), Some(player), 0.0);
                assert!(title.world().player.invincible);
                title.answer(EXISTS, move |args| {
                    assert_eq!(args, PLAYER);
                    [alive.into()]
                });
                trainer.shutdown(host);
            });
            let [a, b] = PLAYER;
            let mut writes = vec![vec![a, b, 1]];
            if alive {
                writes.push(vec![a, b, 0]);
            }
            assert_eq!(title.calls(SET_INVINCIBLE), writes);
            assert_eq!(title.world().player.invincible, !alive);
        }
    }

    #[test]
    fn off_thread_finalizer_does_not_attempt_gameplay_writes() {
        use std::sync::Mutex;

        struct Armed {
            host: Host,
            trainer: Mutex<Trainer>,
        }

        impl NativeMod for Armed {
            fn init(host: Host) -> Result<Self, String> {
                Ok(Self {
                    host,
                    trainer: Mutex::default(),
                })
            }

            fn tick(&self, _: u32, _: f64, _: bool) {
                let game = self.host.game();
                let player = game.player().unwrap();
                let mut trainer = self.trainer.lock().unwrap();
                trainer
                    .run(
                        self.host,
                        game,
                        player,
                        Action::GodMode(Some(true)),
                        ActionSource::Menu,
                    )
                    .unwrap();
                trainer.maintain(self.host, self.host.natives(), Some(player), 0.0);
            }

            fn shutdown(&self) {
                self.trainer.lock().unwrap().shutdown(self.host);
            }
        }

        let title = Title::start::<Armed>();
        let writes = Arc::new(AtomicU64::new(0));
        let retained = Arc::clone(&writes);
        title.answer(SET_INVINCIBLE, move |_| {
            retained.fetch_add(1, Relaxed);
            []
        });
        title.frame();
        assert_eq!(writes.load(Relaxed), 1);
        drop(title);
        assert_eq!(writes.load(Relaxed), 1);
    }
}
