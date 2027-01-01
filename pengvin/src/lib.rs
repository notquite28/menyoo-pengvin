mod body;
mod cash;
mod gameplay;
mod heat;
mod karma;
mod locations;
mod macros;
mod native_actions;
mod preset;
mod prompts;
mod relationship;
mod spawn_position;
mod spawn_seat;
mod stock_stats;
mod title_memory;
mod travel;
mod vehicle_ops;
mod vehicle_parts;
mod waypoints;
mod weapon_ops;
mod world_ops;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gameplay::{Action, ActionSource, Trainer};
use pengvin_kit::pengvin_mod::vehicles::{VEHICLES, VehicleCategory};
use pengvin_kit::prelude::*;
use preset::Entry;
use spawn_position::Placement;

const SPAWN: &str = "pengvin:spawn_vehicle";
const SPAWN_RESULT: &str = "pengvin:spawn_vehicle_result";
const SPAWN_TIMEOUT: Duration = Duration::from_secs(65);
const ROWS: usize = 8;
const MAX_FAVORITES: usize = 64;
const MAX_FAVORITES_BYTES: u64 = 32 * 1024;
const FAVORITES_FILE: &str = "MenuFavourites.tsv";
const CASH_REFRESH_SECONDS: f64 = 0.25;
const PAD_OPEN: u32 = PAD_RIGHT_SHOULDER | PAD_DPAD_DOWN;
const PAD_PAGING: u32 = PAD_LEFT_SHOULDER | PAD_RIGHT_SHOULDER;
const THEMES: &[&str] = &["Modern", "Classic"];

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum SpawnerFilter {
    #[default]
    All,
    Saved,
    Category(SpawnerCategory),
}

#[derive(Clone, Copy, Eq, PartialEq)]
#[repr(usize)]
enum SpawnerCategory {
    Super,
    Sports,
    SportsClassics,
    Muscle,
    CoupesSedans,
    SuvsPickups,
    VansBuses,
    IndustrialUtility,
    OffRoad,
    Motorcycles,
    CyclesTrains,
    Boats,
    Helicopters,
    Planes,
    EmergencyMilitary,
}

impl SpawnerCategory {
    #[allow(
        unreachable_patterns,
        reason = "The pinned SDK has only bucketed categories"
    )]
    fn from_vehicle(category: VehicleCategory) -> Option<Self> {
        Some(match category {
            VehicleCategory::Super => Self::Super,
            VehicleCategory::Sports => Self::Sports,
            VehicleCategory::SportsClassics => Self::SportsClassics,
            VehicleCategory::Muscle => Self::Muscle,
            VehicleCategory::CoupesSedans => Self::CoupesSedans,
            VehicleCategory::SuvsPickups => Self::SuvsPickups,
            VehicleCategory::VansBuses => Self::VansBuses,
            VehicleCategory::IndustrialUtility => Self::IndustrialUtility,
            VehicleCategory::OffRoad => Self::OffRoad,
            VehicleCategory::Motorcycles => Self::Motorcycles,
            VehicleCategory::Bicycles | VehicleCategory::TrailersTrains => Self::CyclesTrains,
            VehicleCategory::Boats => Self::Boats,
            VehicleCategory::Helicopters => Self::Helicopters,
            VehicleCategory::Planes => Self::Planes,
            VehicleCategory::EmergencyMilitary => Self::EmergencyMilitary,
            _ => return None,
        })
    }
}

struct VehicleCatalog {
    entries: Vec<Entry>,
    saved_len: usize,
    categories: [Box<[usize]>; 15],
}

enum VehicleList<'a> {
    Prefix(usize),
    Indexed(&'a [usize]),
}

impl VehicleList<'_> {
    fn len(&self) -> usize {
        match self {
            Self::Prefix(len) => *len,
            Self::Indexed(indices) => indices.len(),
        }
    }

    fn entry_index(&self, row: usize) -> Option<usize> {
        match self {
            Self::Prefix(len) => (row < *len).then_some(row),
            Self::Indexed(indices) => indices.get(row).copied(),
        }
    }
}

impl VehicleCatalog {
    fn new(entries: Vec<Entry>, saved_len: usize) -> Self {
        let mut categories = std::array::from_fn(|_| Vec::new());
        for (index, entry) in entries.iter().enumerate() {
            if let Some(category) = SpawnerCategory::from_vehicle(entry.vehicle.category) {
                categories[category as usize].push(index);
            }
        }
        Self {
            entries,
            saved_len,
            categories: categories.map(Vec::into_boxed_slice),
        }
    }

    fn list(&self, filter: SpawnerFilter) -> VehicleList<'_> {
        match filter {
            SpawnerFilter::All => VehicleList::Prefix(self.entries.len()),
            SpawnerFilter::Saved => VehicleList::Prefix(self.saved_len),
            SpawnerFilter::Category(category) => {
                VehicleList::Indexed(&self.categories[category as usize])
            }
        }
    }
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Page {
    #[default]
    Main,
    Favourites,
    Search,
    Player,
    Health,
    Movement,
    BodyStats,
    Physique,
    OfficialPhysique,
    Cash,
    Relationship,
    CriminalProfile,
    Wanted,
    Vehicle,
    ApexParts,
    ApexSlot(usize),
    Spawner,
    SpawnerSearch,
    SpawnerFolders,
    SpawnerCars,
    SpawnerBikes,
    SpawnerAircraft,
    SpawnerSpecial,
    Teleport,
    SavedLocations,
    DeleteLocation,
    LandmarkTeleport,
    WaypointManager,
    WaypointPresets,
    SavedWaypoints,
    World,
    WorldTime,
    WorldWeather,
    Population,
    WeatherGroups,
    WeatherGroup,
    Weapons,
    WeaponLocker,
    WeaponGrant,
    AttachmentsAdd,
    AttachmentsRemove,
    Loadouts,
    LoadoutDelete,
    Scripts,
}

#[derive(Clone, Copy)]
enum Selector {
    KarmaTier,
    KarmaScore,
    KarmaTarget,
    RelationshipPoints,
    WantedLevel,
    CashAmount,
    ClockHour,
    ClockMinute,
    PedDensity,
    TrafficDensity,
}

#[derive(Clone, Copy)]
enum CashOp {
    AddPocket,
    RemovePocket,
    ZeroPocket,
    AddBuckMe,
    RemoveBuckMe,
    ZeroBuckMe,
}

const CASH_AMOUNTS: [i64; 6] = [100, 500, 1_000, 5_000, 10_000, 25_000];

const KARMA_TARGETS: [&str; 3] = ["Jason", "Lucia", "Both"];

#[derive(Clone, Copy)]
enum KarmaAction {
    Read,
    Clear,
    Lock,
    ResetHistory,
}

const KARMA_TIERS: [&str; 5] = [
    "Professional",
    "Hardened",
    "Violent",
    "Psycho",
    "Irredeemable",
];

#[derive(Clone, Copy)]
struct Selectors {
    karma_tier: usize,
    karma_score: f32,
    karma_target: usize,
    relationship_points: i32,
    wanted_level: u8,
    cash_amount: usize,
    clock_hour: u8,
    clock_minute: u8,
    density: [u8; 2],
}

impl Default for Selectors {
    fn default() -> Self {
        Self {
            karma_tier: 0,
            karma_score: 0.0,
            karma_target: 2,
            relationship_points: 50,
            wanted_level: 0,
            cash_amount: 2,
            clock_hour: 12,
            clock_minute: 0,
            density: [100; 2],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PromptKind {
    LicensePlate,
    ExactTravel,
    VehicleSearch,
    MenuSearch,
    LoadoutName,
}

impl PromptKind {
    fn label(self) -> &'static str {
        match self {
            Self::LicensePlate => "License plate (6 characters)",
            Self::ExactTravel => "Coordinates (X, Y, Z)",
            Self::VehicleSearch => "Search vehicles by name or model",
            Self::MenuSearch => "Search menu options",
            Self::LoadoutName => "Loadout name (letters, digits, spaces, - and _)",
        }
    }
}

struct Prompt {
    kind: PromptKind,
    buffer: String,
}

impl Prompt {
    fn push(&mut self, ch: char) {
        match self.kind {
            PromptKind::LicensePlate if ch.is_ascii_alphanumeric() && self.buffer.len() < 6 => {
                self.buffer.push(ch.to_ascii_uppercase());
            }
            PromptKind::LoadoutName
                if self.buffer.len() < 64
                    && (ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_')) =>
            {
                self.buffer.push(ch);
            }
            PromptKind::VehicleSearch | PromptKind::MenuSearch
                if self.buffer.len() + ch.len_utf8() <= 96 && !ch.is_control() =>
            {
                self.buffer.push(ch);
            }
            PromptKind::ExactTravel
                if self.buffer.len() < 96
                    && (ch.is_ascii_digit()
                        || matches!(ch, ' ' | ',' | '.' | '-' | '+' | 'e' | 'E')) =>
            {
                self.buffer.push(ch);
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
enum Item {
    Page(Page),
    Action(Action),
    Prompt(PromptKind),
    Request(Request),
    SpawnerFilter(SpawnerFilter),
    WeatherGroup(usize),
    Selector(Selector),
    ApplySelector(Selector),
    KarmaAction(KarmaAction),
    CashAction(CashOp),
    ApplyClock,
}

const SPAWNER_FOLDER_ROWS: &[(&str, Item)] = &[
    ("Cars & Trucks", Item::Page(Page::SpawnerCars)),
    ("Bikes & Off-Road", Item::Page(Page::SpawnerBikes)),
    ("Aircraft & Boats", Item::Page(Page::SpawnerAircraft)),
    ("Special & Saved", Item::Page(Page::SpawnerSpecial)),
    (
        "Search Vehicles...",
        Item::Prompt(PromptKind::VehicleSearch),
    ),
];

const SPAWNER_CAR_ROWS: &[(&str, Item)] = &[
    (
        "Super",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::Super)),
    ),
    (
        "Sports",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::Sports)),
    ),
    (
        "Sports Classics",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::SportsClassics)),
    ),
    (
        "Muscle",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::Muscle)),
    ),
    (
        "Coupes, Sedans & Compacts",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::CoupesSedans)),
    ),
    (
        "SUVs & Pickups",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::SuvsPickups)),
    ),
    (
        "Vans & Buses",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::VansBuses)),
    ),
    (
        "Trucks & Utility",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::IndustrialUtility)),
    ),
];

const SPAWNER_BIKE_ROWS: &[(&str, Item)] = &[
    (
        "Off-Road",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::OffRoad)),
    ),
    (
        "Motorcycles",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::Motorcycles)),
    ),
    (
        "Cycles & Trains",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::CyclesTrains)),
    ),
];

const SPAWNER_AIRCRAFT_ROWS: &[(&str, Item)] = &[
    (
        "Boats",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::Boats)),
    ),
    (
        "Helicopters",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::Helicopters)),
    ),
    (
        "Planes",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::Planes)),
    ),
];

const SPAWNER_SPECIAL_ROWS: &[(&str, Item)] = &[
    (
        "Emergency & Military",
        Item::SpawnerFilter(SpawnerFilter::Category(SpawnerCategory::EmergencyMilitary)),
    ),
    ("Saved Vehicles", Item::SpawnerFilter(SpawnerFilter::Saved)),
    ("All Vehicles", Item::SpawnerFilter(SpawnerFilter::All)),
];

const WEATHER_GROUPS: &[(&str, &[usize])] = &[
    ("Clear & Fair", &[0, 1, 2, 3, 4]),
    ("Clouds", &[5, 6, 7, 8, 9, 10, 11]),
    ("Haze & Mist", &[12, 13, 14, 15, 16]),
    ("Fog", &[17, 18, 19]),
    ("Rain", &[20, 21, 22, 23, 24, 25]),
    ("Storms", &[26, 27, 28, 29, 30, 31]),
    ("Special", &[32]),
];

const WEATHER_GROUP_ROWS: &[(&str, Item)] = &[
    ("Clear & Fair", Item::WeatherGroup(0)),
    ("Clouds", Item::WeatherGroup(1)),
    ("Haze & Mist", Item::WeatherGroup(2)),
    ("Fog", Item::WeatherGroup(3)),
    ("Rain", Item::WeatherGroup(4)),
    ("Storms", Item::WeatherGroup(5)),
    ("Special", Item::WeatherGroup(6)),
];

#[derive(Clone, Copy)]
enum Request {
    Spawn(usize),
    Action(Action),
    RunScript(usize),
    StopScript,
    SaveLocation,
    SaveWaypoint,
    DeleteLocation(usize),
    RescanApexParts,
    InstallApexPart { slot: u32, part: u32 },
}

impl Page {
    fn is_apex(self) -> bool {
        matches!(self, Self::ApexParts | Self::ApexSlot(_))
    }

    fn title(self) -> &'static str {
        match self {
            Self::Main => "Main Menu",
            Self::Favourites => "Favourites",
            Self::Search => "Search Results",
            Self::Player => "Player",
            Self::Health => "Health & Recovery",
            Self::Movement => "Movement & Physics",
            Self::BodyStats => "Body & Stats",
            Self::Physique => "Physique Presets",
            Self::OfficialPhysique => "Story Physique Presets",
            Self::Cash => "Cash & BuckMe",
            Self::Relationship => "Relationship",
            Self::CriminalProfile => "Criminal Profile & Karma",
            Self::Wanted => "Set Wanted Level",
            Self::Vehicle => "Vehicle",
            Self::ApexParts => "Apex Parts",
            Self::ApexSlot(_) => "Slot Parts",
            Self::Spawner => "Vehicle Spawner",
            Self::SpawnerSearch => "Vehicle Search",
            Self::SpawnerFolders => "Vehicle Categories",
            Self::SpawnerCars => "Cars & Trucks",
            Self::SpawnerBikes => "Bikes & Off-Road",
            Self::SpawnerAircraft => "Aircraft & Boats",
            Self::SpawnerSpecial => "Special & Saved",
            Self::Teleport => "Teleport",
            Self::SavedLocations => "Saved Locations",
            Self::DeleteLocation => "Delete Saved Location",
            Self::LandmarkTeleport => "Teleport to Landmark",
            Self::WaypointManager => "Waypoint Manager",
            Self::WaypointPresets => "GTA VI Landmarks",
            Self::SavedWaypoints => "Saved Waypoints",
            Self::World => "World",
            Self::WorldTime => "Time",
            Self::WorldWeather => "Weather",
            Self::Population => "Population Density",
            Self::WeatherGroups => "All Weather Presets",
            Self::WeatherGroup => "Weather Presets",
            Self::Weapons => "Weapons",
            Self::WeaponLocker => "Weapon Locker",
            Self::WeaponGrant => "Grant Weapon",
            Self::AttachmentsAdd => "Equip Attachment",
            Self::AttachmentsRemove => "Remove Attachment",
            Self::Loadouts => "Weapon Loadouts",
            Self::LoadoutDelete => "Delete Loadout",
            Self::Scripts => "Scripts & Macros",
        }
    }

    fn from_title(title: &str) -> Option<Self> {
        Some(match title {
            "Main Menu" => Self::Main,
            "Favourites" => Self::Favourites,
            "Player" => Self::Player,
            "Health & Recovery" => Self::Health,
            "Movement & Physics" => Self::Movement,
            "Body & Stats" => Self::BodyStats,
            "Physique Presets" => Self::Physique,
            "Story Physique Presets" => Self::OfficialPhysique,
            "Cash & BuckMe" => Self::Cash,
            "Relationship" => Self::Relationship,
            "Criminal Profile & Karma" => Self::CriminalProfile,
            "Set Wanted Level" => Self::Wanted,
            "Vehicle" => Self::Vehicle,
            "Apex Parts" => Self::ApexParts,
            "Vehicle Spawner" => Self::Spawner,
            "Vehicle Search" => Self::SpawnerSearch,
            "Vehicle Categories" => Self::SpawnerFolders,
            "Cars & Trucks" => Self::SpawnerCars,
            "Bikes & Off-Road" => Self::SpawnerBikes,
            "Aircraft & Boats" => Self::SpawnerAircraft,
            "Special & Saved" => Self::SpawnerSpecial,
            "Teleport" => Self::Teleport,
            "Saved Locations" => Self::SavedLocations,
            "Delete Saved Location" => Self::DeleteLocation,
            "Teleport to Landmark" => Self::LandmarkTeleport,
            "Waypoint Manager" => Self::WaypointManager,
            "GTA VI Landmarks" => Self::WaypointPresets,
            "Saved Waypoints" => Self::SavedWaypoints,
            "World" => Self::World,
            "Time" => Self::WorldTime,
            "Weather" => Self::WorldWeather,
            "Population Density" => Self::Population,
            "All Weather Presets" => Self::WeatherGroups,
            "Weapons" => Self::Weapons,
            "Weapon Locker" => Self::WeaponLocker,
            "Grant Weapon" => Self::WeaponGrant,
            "Equip Attachment" => Self::AttachmentsAdd,
            "Remove Attachment" => Self::AttachmentsRemove,
            "Weapon Loadouts" => Self::Loadouts,
            "Delete Loadout" => Self::LoadoutDelete,
            "Scripts & Macros" => Self::Scripts,
            _ => return None,
        })
    }

    fn rows(self) -> &'static [(&'static str, Item)] {
        use Action::*;
        use Item::{Action as Do, Page as Open};
        match self {
            Self::Main => &[
                ("Favourites", Open(Self::Favourites)),
                ("Player", Open(Self::Player)),
                ("Vehicle", Open(Self::Vehicle)),
                ("Teleport", Open(Self::Teleport)),
                ("Search...", Item::Prompt(PromptKind::MenuSearch)),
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
                ("Relationship", Open(Self::Relationship)),
                ("Criminal Profile & Karma", Open(Self::CriminalProfile)),
                ("Physique Presets", Open(Self::Physique)),
                ("Story Physique Presets", Open(Self::OfficialPhysique)),
                ("Reset Body", Do(ResetPhysique)),
            ],
            Self::Relationship => &[
                ("Read Relationship", Do(ReadRelationship)),
                (
                    "Relationship Points",
                    Item::Selector(Selector::RelationshipPoints),
                ),
                (
                    "Apply Relationship",
                    Item::ApplySelector(Selector::RelationshipPoints),
                ),
                ("Lock Relationship", Do(ToggleRelationshipLock)),
            ],
            Self::CriminalProfile => &[
                ("Read Profile & Karma", Item::KarmaAction(KarmaAction::Read)),
                ("Protagonist", Item::Selector(Selector::KarmaTarget)),
                ("Profile", Item::Selector(Selector::KarmaTier)),
                ("Apply Profile", Item::ApplySelector(Selector::KarmaTier)),
                ("Karma Score", Item::Selector(Selector::KarmaScore)),
                (
                    "Apply Karma Score",
                    Item::ApplySelector(Selector::KarmaScore),
                ),
                ("Clear Irredeemable", Item::KarmaAction(KarmaAction::Clear)),
                ("Lock Profile & Karma", Item::KarmaAction(KarmaAction::Lock)),
                (
                    "Reset Criminal History",
                    Item::KarmaAction(KarmaAction::ResetHistory),
                ),
            ],
            Self::Cash => &[
                ("Refresh Balances", Do(RefreshCash)),
                (
                    "Amount (both accounts)",
                    Item::Selector(Selector::CashAmount),
                ),
                ("Add to Pocket Cash", Item::CashAction(CashOp::AddPocket)),
                (
                    "Remove from Pocket Cash",
                    Item::CashAction(CashOp::RemovePocket),
                ),
                (
                    "Set Pocket Cash to $0",
                    Item::CashAction(CashOp::ZeroPocket),
                ),
                ("Add to BuckMe", Item::CashAction(CashOp::AddBuckMe)),
                ("Remove from BuckMe", Item::CashAction(CashOp::RemoveBuckMe)),
                ("Set BuckMe to $0", Item::CashAction(CashOp::ZeroBuckMe)),
            ],
            Self::Health => &[
                ("Heal & Refill", Do(Heal)),
                ("Refill Stamina", Do(RefillStamina)),
                ("Infinite Stamina", Do(InfiniteStamina)),
                ("Unstick Player", Do(Unstick)),
                ("Refill Focus", Do(RefillFocus)),
                ("Infinite Focus", Do(InfiniteFocus)),
                ("All Buffs", Do(AllBuffs)),
                ("Unlimited Breath", Do(UnlimitedBreath)),
                ("Force Ragdoll", Do(ForceRagdoll)),
                ("Use Nearest Scenario", Do(UseScenario)),
                ("Fix World Prompts", Do(FixWorldPrompts)),
                ("Clear Fatigue", Do(ClearFatigue)),
                ("Fresh Face", Do(FreshFace)),
                ("Disable Hunger & Tiredness", Do(DisableHunger)),
                ("Infinite Cores", Do(InfiniteCores)),
                ("Refill All Cores", Do(RefillAllCores)),
                ("Infinite Armor", Do(InfiniteCore(stock_stats::Core::Armor))),
                (
                    "Infinite Survival Core",
                    Do(InfiniteCore(stock_stats::Core::Survival)),
                ),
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
                ("Wanted Level", Item::Selector(Selector::WantedLevel)),
                (
                    "Apply Wanted Level",
                    Item::ApplySelector(Selector::WantedLevel),
                ),
                ("Clear Pursuit", Do(SetWanted(0))),
            ],
            Self::Vehicle => &[
                ("Vehicle Spawner", Open(Self::SpawnerFolders)),
                ("Repair + Clean Vehicle", Do(RepairAndClean)),
                ("Start Engine", Do(EngineOn)),
                ("Stop Engine", Do(EngineOff)),
                ("Flip Vehicle Upright", Do(FlipUpright)),
                ("Toggle Door Locks", Do(LockDoors)),
                ("Remove Tracker", Do(RemoveTracker)),
                ("Toggle Bulletproof Tires", Do(BulletproofTires)),
                ("Steal Nearest Car", Do(StealNearestCar)),
                (
                    "Set License Plate...",
                    Item::Prompt(PromptKind::LicensePlate),
                ),
                ("Refuel", Do(RefuelVehicle)),
                ("Apex Parts", Open(Self::ApexParts)),
            ],
            Self::ApexParts => &[("Rescan", Item::Request(Request::RescanApexParts))],
            Self::ApexSlot(_) => &[],
            Self::Teleport => &[
                ("Teleport to Waypoint", Do(Waypoint)),
                ("Forward (+5m)", Do(TeleportForward)),
                ("Remember Current Location", Do(SaveLocation)),
                ("Return to Remembered Location", Do(ReturnToLocation)),
                ("Teleport to Landmark", Open(Self::LandmarkTeleport)),
                ("Waypoint Manager", Open(Self::WaypointManager)),
                ("Saved Locations", Open(Self::SavedLocations)),
                ("Teleport to XYZ...", Item::Prompt(PromptKind::ExactTravel)),
                ("Copy Coordinates", Do(CopyCoordinates)),
                ("Return to Pre-Teleport Position", Do(ReturnBeforeTeleport)),
                ("Delete Saved Location", Open(Self::DeleteLocation)),
            ],
            Self::WaypointManager => &[
                ("GTA VI Landmarks", Open(Self::WaypointPresets)),
                ("Saved Waypoints", Open(Self::SavedWaypoints)),
                ("Save Active Map Pin", Item::Request(Request::SaveWaypoint)),
                ("Clear Map Pin", Do(ClearWaypoint)),
            ],
            Self::SavedWaypoints => &[("Save Active Map Pin", Item::Request(Request::SaveWaypoint))],
            Self::WaypointPresets | Self::LandmarkTeleport | Self::DeleteLocation => &[],
            Self::World => &[
                ("Time", Open(Self::WorldTime)),
                ("Weather", Open(Self::WorldWeather)),
                ("Population Density", Open(Self::Population)),
                ("Pause Trainer Effects", Do(PauseTrainer)),
                ("Restart Checkpoint", Do(RestartCheckpoint)),
            ],
            Self::Population => &[
                ("Ped Density", Item::Selector(Selector::PedDensity)),
                (
                    "Apply Ped Density",
                    Item::ApplySelector(Selector::PedDensity),
                ),
                ("Traffic Density", Item::Selector(Selector::TrafficDensity)),
                (
                    "Apply Traffic Density",
                    Item::ApplySelector(Selector::TrafficDensity),
                ),
                ("Reset Population Density", Do(ResetDensity)),
            ],
            Self::WorldTime => &[
                ("Clock Hour", Item::Selector(Selector::ClockHour)),
                ("Clock Minute", Item::Selector(Selector::ClockMinute)),
                ("Apply Clock Time", Item::ApplyClock),
                ("Dawn", Do(SetTime(6, 0, 0))),
                ("Noon", Do(SetTime(12, 0, 0))),
                ("Dusk", Do(SetTime(18, 0, 0))),
                ("Midnight", Do(SetTime(0, 0, 0))),
                ("Toggle Bullet Time", Do(ToggleBulletTime)),
                ("Toggle Freeze Clock", Do(FreezeClock)),
            ],
            Self::WorldWeather => &[
                ("Clear Skies", Do(Weather("am_clear"))),
                ("Overcast", Do(Weather("am_overcast"))),
                ("Fog", Do(Weather("am_fog"))),
                ("Rain", Do(Weather("am_rain"))),
                ("Return Weather to Game", Do(ReleaseWeather)),
                ("All Weather Presets", Open(Self::WeatherGroups)),
            ],
            Self::WeatherGroups => WEATHER_GROUP_ROWS,
            Self::Weapons => &[
                ("Weapon Locker", Open(Self::WeaponLocker)),
                ("Grant Weapon", Open(Self::WeaponGrant)),
                ("Refill All Ammo", Do(RefillAllAmmo)),
                ("Clean Active Weapon", Do(CleanActiveWeapon)),
                ("Cycle Ammo Variant", Do(CycleWeaponAmmo)),
                ("Balanced Loadout", Do(GranularBalance)),
                ("Equip Attachment", Open(Self::AttachmentsAdd)),
                ("Remove Attachment", Open(Self::AttachmentsRemove)),
                ("Weapon Loadouts", Open(Self::Loadouts)),
                ("Delete Loadout", Open(Self::LoadoutDelete)),
                ("Refill Current Weapon", Do(RefillAmmo)),
                ("Toggle Infinite Ammo", Do(InfiniteAmmo)),
                ("Toggle No Reload", Do(NoReload)),
            ],
            Self::Loadouts => &[(
                "Save Current Loadout...",
                Item::Prompt(PromptKind::LoadoutName),
            )],
            Self::WeaponLocker
            | Self::WeaponGrant
            | Self::AttachmentsAdd
            | Self::AttachmentsRemove
            | Self::LoadoutDelete => &[],
            Self::Spawner | Self::SpawnerSearch | Self::Favourites | Self::Search => &[],
            Self::SpawnerFolders => SPAWNER_FOLDER_ROWS,
            Self::SpawnerCars => SPAWNER_CAR_ROWS,
            Self::SpawnerBikes => SPAWNER_BIKE_ROWS,
            Self::SpawnerAircraft => SPAWNER_AIRCRAFT_ROWS,
            Self::SpawnerSpecial => SPAWNER_SPECIAL_ROWS,
            Self::Scripts => &[("Stop Running Script", Item::Request(Request::StopScript))],
            Self::SavedLocations => &[("Save This Location", Item::Request(Request::SaveLocation))],
            Self::WeatherGroup | Self::Physique | Self::OfficialPhysique => &[],
        }
    }
}

#[derive(Clone, Copy)]
struct MenuSearchHit {
    page: Page,
    row: usize,
}

fn collect_menu_matches(page: Page, query: &str, hits: &mut Vec<MenuSearchHit>) {
    fn contains_term(text: &str, term: &str) -> bool {
        text.as_bytes()
            .windows(term.len())
            .any(|bytes| bytes.eq_ignore_ascii_case(term.as_bytes()))
    }

    for (row, &(label, item)) in page.rows().iter().enumerate() {
        if !matches!(item, Item::Prompt(PromptKind::MenuSearch))
            && query.split_whitespace().all(|term| {
                contains_term(label, term) || contains_term(page.title(), term)
            })
        {
            hits.push(MenuSearchHit { page, row });
        }
        if let Item::Page(child) = item {
            collect_menu_matches(child, query, hits);
        }
    }
}

struct Notice {
    text: String,
    until: Instant,
}

struct SpawnFollowup {
    snapshot: spawn_seat::Snapshot,
    options: preset::VehicleOptions,
    seat_player: bool,
    road: bool,
}

#[derive(Clone, Copy)]
struct Favorite {
    page: Page,
    label: &'static str,
}

struct ApexSelection {
    vehicle: [u64; 2],
    slot: u32,
    part: Option<u32>,
}

#[derive(Default)]
struct ApexPartsMenu {
    vehicle: Option<Result<[u64; 2], &'static str>>,
    garage: Option<Arc<vehicle_parts::Garage>>,
    equipped: Option<u32>,
    restore: Option<ApexSelection>,
}

#[derive(Default)]
struct SearchOrigin {
    page: Page,
    row: usize,
    apex: Option<ApexSelection>,
}

#[derive(Default)]
struct Menu {
    open: bool,
    page: Page,
    selected: usize,
    queued: Option<Request>,
    pending: Option<Instant>,
    seat: Option<SpawnFollowup>,
    seat_ready: bool,
    seat_unavailable: bool,
    status: String,
    pad_previous: u32,
    saved_locations: Vec<locations::Location>,
    favorites: Vec<Favorite>,
    favorites_load_failed: bool,
    menu_matches: Vec<MenuSearchHit>,
    search_origin: SearchOrigin,
    spawner_filter: SpawnerFilter,
    vehicle_matches: Vec<usize>,
    apex: ApexPartsMenu,
    weapons: Vec<weapon_ops::Weapon>,
    owned_weapons: Vec<weapon_ops::Weapon>,
    attachments: Vec<weapon_ops::Attachment>,
    loadouts: Vec<String>,
    observed_page: Option<Page>,
    spawner_parent: Option<Page>,
    weather_group: usize,
    selectors: Selectors,
    player_toggles: [Option<bool>; 2],
    ammo_toggles: [Option<bool>; 2],
    tires: Option<bool>,
    locked: Option<bool>,
    invisible: Option<bool>,
    stamina: Option<bool>,
    focus_infinite: bool,
    all_buffs: bool,
    unlimited_breath: Option<bool>,
    clock_frozen: Option<bool>,
    paused: bool,
    movement: [Option<bool>; 7],
    disable_hunger: bool,
    bullet_time: bool,
    infinite_cores: bool,
    individual_cores: [bool; 2],
    relationship_locked: bool,
    cash_balances: Option<(i64, i64)>,
    cash_poll: Option<([u64; 2], f64)>,
    prompt: Option<Prompt>,
    notice: Option<Notice>,
}

impl Menu {
    fn adjust_selector(&mut self, selector: Selector, delta: i32) {
        match selector {
            Selector::KarmaTier => {
                self.selectors.karma_tier = (self.selectors.karma_tier as i32 + delta)
                    .rem_euclid(KARMA_TIERS.len() as i32)
                    as usize;
            }
            Selector::KarmaScore => {
                self.selectors.karma_score =
                    (self.selectors.karma_score + delta as f32 * 5.0).clamp(-100.0, 10.0);
            }
            Selector::KarmaTarget => {
                self.selectors.karma_target = (self.selectors.karma_target as i32 + delta)
                    .rem_euclid(KARMA_TARGETS.len() as i32)
                    as usize;
            }
            Selector::RelationshipPoints => {
                self.selectors.relationship_points =
                    (self.selectors.relationship_points + delta * 5).clamp(0, 100);
            }
            Selector::WantedLevel => {
                self.selectors.wanted_level =
                    (i32::from(self.selectors.wanted_level) + delta).rem_euclid(7) as u8;
            }
            Selector::CashAmount => {
                self.selectors.cash_amount = (self.selectors.cash_amount as i32 + delta)
                    .rem_euclid(CASH_AMOUNTS.len() as i32)
                    as usize;
            }
            Selector::ClockHour => {
                self.selectors.clock_hour =
                    (i32::from(self.selectors.clock_hour) + delta).rem_euclid(24) as u8;
            }
            Selector::ClockMinute => {
                self.selectors.clock_minute =
                    (i32::from(self.selectors.clock_minute) + delta * 5).rem_euclid(60) as u8;
            }
            Selector::PedDensity | Selector::TrafficDensity => {
                let selected = &mut self.selectors.density
                    [usize::from(matches!(selector, Selector::TrafficDensity))];
                *selected = (i32::from(*selected) + delta * 25).clamp(0, 100) as u8;
            }
        }
    }

    fn selector_value(&self, selector: Selector) -> String {
        match selector {
            Selector::KarmaTier => KARMA_TIERS[self.selectors.karma_tier].to_owned(),
            Selector::KarmaScore => format!("{:+.0}", self.selectors.karma_score),
            Selector::KarmaTarget => KARMA_TARGETS[self.selectors.karma_target].to_owned(),
            Selector::RelationshipPoints => self.selectors.relationship_points.to_string(),
            Selector::WantedLevel => match self.selectors.wanted_level {
                0 => "Clear".into(),
                1 => "1 star".into(),
                stars => format!("{stars} stars"),
            },
            Selector::CashAmount => format_money(CASH_AMOUNTS[self.selectors.cash_amount]),
            Selector::ClockHour => format!("{:02}", self.selectors.clock_hour),
            Selector::ClockMinute => format!("{:02}", self.selectors.clock_minute),
            Selector::PedDensity | Selector::TrafficDensity => format!(
                "{}%",
                self.selectors.density[usize::from(matches!(selector, Selector::TrafficDensity))]
            ),
        }
    }

    fn selected_cash_amount(&self) -> i64 {
        CASH_AMOUNTS[self.selectors.cash_amount]
    }

    fn karma_target(&self) -> karma::Target {
        match self.selectors.karma_target {
            0 => karma::Target::Jason,
            1 => karma::Target::Lucia,
            _ => karma::Target::Both,
        }
    }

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
            Action::AllBuffs => Some(self.all_buffs),
            Action::UnlimitedBreath => self.unlimited_breath,
            Action::DisableHunger => Some(self.disable_hunger),
            Action::ToggleBulletTime => Some(self.bullet_time),
            Action::InfiniteCores => Some(self.infinite_cores),
            Action::InfiniteCore(core) => Some(self.individual_cores[core as usize]),
            Action::FreezeClock => self.clock_frozen,
            Action::PauseTrainer => Some(self.paused),
            Action::FastRun => self.movement[0],
            Action::FastSwim => self.movement[1],
            Action::NoRagdoll => self.movement[2],
            Action::Unflinchable => self.movement[3],
            Action::DrunkMode => self.movement[4],
            Action::AutoClean => self.movement[5],
            Action::NoSlowMo => self.movement[6],
            Action::ToggleRelationshipLock => Some(self.relationship_locked),
            _ => return None,
        })
    }

    fn close(&mut self, host: Host) {
        self.open = false;
        if matches!(self.page, Page::ApexSlot(_)) {
            self.visit(Page::ApexParts);
        }
        if self.page == Page::ApexParts {
            self.apex = ApexPartsMenu::default();
            self.status.clear();
        }
        self.queued = None;
        self.pad_previous = 0;
        self.prompt = None;
        host.input_ext().set_want_text(false);
        let _ = host.input().focus(false);
    }

    fn drain_prompt_text(&mut self, host: Host) {
        if let Some(prompt) = self.prompt.as_mut() {
            let mut typed = String::new();
            host.input_ext().drain_typed(&mut typed);
            for ch in typed.chars() {
                prompt.push(ch);
            }
        }
    }

    fn cancel_prompt(&mut self, host: Host) {
        self.prompt = None;
        host.input_ext().set_want_text(false);
    }

    fn submit_prompt(&mut self, host: Host, catalog: &VehicleCatalog) {
        self.drain_prompt_text(host);
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        host.input_ext().set_want_text(false);
        match prompt.kind {
            PromptKind::LicensePlate => {
                if prompt.buffer.len() != 6 {
                    self.status = "Enter a 6-character license plate".into();
                    return;
                }
                let plate = vehicle_ops::sanitize_plate(&prompt.buffer);
                self.queued = Some(Request::Action(Action::SetLicensePlate(plate)));
            }
            PromptKind::ExactTravel => match travel::parse_coordinates(&prompt.buffer) {
                Ok(at) => self.queued = Some(Request::Action(Action::ExactTravel(at))),
                Err(message) => self.status = message.into(),
            },
            PromptKind::LoadoutName => {
                if prompt.buffer.trim().is_empty() {
                    self.status = "Enter a loadout name".into();
                    return;
                }
                let mut bytes = [0u8; 64];
                bytes[..prompt.buffer.len()].copy_from_slice(prompt.buffer.as_bytes());
                self.queued = Some(Request::Action(Action::SaveLoadout(bytes)));
            }
            PromptKind::VehicleSearch => {
                let query = prompt.buffer.trim().to_lowercase();
                if query.is_empty() {
                    self.status = "Enter a vehicle name or model".into();
                    return;
                }
                self.vehicle_matches.clear();
                self.vehicle_matches
                    .extend(
                        catalog
                            .entries
                            .iter()
                            .enumerate()
                            .filter_map(|(index, entry)| {
                                (entry.label.to_lowercase().contains(&query)
                                    || entry.vehicle.model.to_lowercase().contains(&query))
                                .then_some(index)
                            }),
                    );
                self.status = format!("{} vehicles match", self.vehicle_matches.len());
                self.visit(Page::SpawnerSearch);
            }
            PromptKind::MenuSearch => {
                let query = prompt.buffer.trim();
                if query.is_empty() {
                    return;
                }
                if self.page != Page::Search {
                    self.search_origin = if self.page.is_apex() {
                        SearchOrigin {
                            page: Page::ApexParts,
                            row: 0,
                            apex: self.apex_selection(),
                        }
                    } else {
                        SearchOrigin {
                            page: self.page,
                            row: self.selected,
                            apex: None,
                        }
                    };
                }
                self.menu_matches.clear();
                collect_menu_matches(Page::Main, query, &mut self.menu_matches);
                self.status.clear();
                self.visit(Page::Search);
            }
        }
    }

    fn visit(&mut self, page: Page) {
        if self.page.is_apex() && self.page != page {
            if matches!(
                self.queued,
                Some(Request::RescanApexParts | Request::InstallApexPart { .. })
            ) {
                self.queued = None;
            }
            if page.is_apex() {
                self.apex.equipped = None;
            } else {
                self.apex = ApexPartsMenu::default();
            }
        }
        if page.is_apex() && !self.page.is_apex() {
            self.status.clear();
        }
        self.page = page;
        self.selected = 0;
    }

    fn apex_slots(&self) -> &[vehicle_parts::Slot] {
        self.apex.garage.as_ref().map_or(&[], |garage| &garage.slots)
    }

    fn apex_slot(&self) -> Option<&vehicle_parts::Slot> {
        match self.page {
            Page::ApexSlot(index) => self.apex_slots().get(index),
            _ => None,
        }
    }

    fn apex_selection(&self) -> Option<ApexSelection> {
        let garage = self.apex.garage.as_ref()?;
        let (slot, part) = match self.page {
            Page::ApexParts => (
                garage
                    .slots
                    .get(self.selected.checked_sub(self.page.rows().len())?)?,
                None,
            ),
            Page::ApexSlot(index) => {
                let slot = garage.slots.get(index)?;
                (slot, slot.parts.get(self.selected).map(|part| part.hash))
            }
            _ => return None,
        };
        Some(ApexSelection {
            vehicle: garage.vehicle,
            slot: slot.hash,
            part,
        })
    }

    fn restore_apex_selection(&mut self, selection: ApexSelection, garage: &vehicle_parts::Garage) {
        if selection.vehicle != garage.vehicle {
            return;
        }
        let Some(index) = garage
            .slots
            .iter()
            .position(|slot| slot.hash == selection.slot)
        else {
            return;
        };
        if let Some(part) = selection.part {
            self.visit(Page::ApexSlot(index));
            self.selected = garage.slots[index]
                .parts
                .iter()
                .position(|item| item.hash == part)
                .unwrap_or(0);
            self.status.clear();
        } else {
            self.selected = Page::ApexParts.rows().len() + index;
        }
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

    fn count(&self, catalog: &VehicleCatalog, scripts: usize) -> usize {
        let list_count = match self.page {
            Page::ApexParts => self.apex_slots().len(),
            Page::ApexSlot(_) => self.apex_slot().map_or(1, |slot| slot.parts.len().max(1)),
            Page::Spawner => catalog.list(self.spawner_filter).len(),
            Page::SpawnerSearch => self.vehicle_matches.len().max(1),
            Page::Search => self.menu_matches.len(),
            Page::Scripts => scripts,
            Page::Favourites => self.favorites.len().max(1),
            Page::SavedLocations | Page::SavedWaypoints => self.saved_locations.len(),
            Page::DeleteLocation => self.saved_locations.len().max(1),
            Page::Physique => body::PRESET_LABELS.len(),
            Page::OfficialPhysique => body::OFFICIAL_PRESET_LABELS.len(),
            Page::WaypointPresets | Page::LandmarkTeleport => waypoints::PRESETS.len(),
            Page::WeatherGroup => WEATHER_GROUPS[self.weather_group].1.len(),
            Page::WeaponLocker => self.owned_weapons.len().max(1),
            Page::WeaponGrant => self.weapons.len().max(1),
            Page::AttachmentsAdd | Page::AttachmentsRemove => self.attachments.len().max(1),
            Page::Loadouts => self.loadouts.len(),
            Page::LoadoutDelete => self.loadouts.len().max(1),
            _ => 0,
        };
        self.page.rows().len() + list_count
    }

    fn clamp_selection(&mut self, catalog: &VehicleCatalog, scripts: usize) {
        self.selected = self
            .selected
            .min(self.count(catalog, scripts).saturating_sub(1));
    }

    fn navigate(&mut self, key: u8, repeat: bool, catalog: &VehicleCatalog, scripts: usize) {
        match key {
            VK_ESCAPE if !repeat => self.open = false,
            VK_BACK if !repeat => match self.page {
                Page::Main => self.open = false,
                Page::ApexParts => self.back_to(Page::Vehicle),
                Page::ApexSlot(index) => {
                    self.visit(Page::ApexParts);
                    self.selected = Page::ApexParts.rows().len() + index;
                }
                Page::Spawner => {
                    self.back_to(self.spawner_parent.unwrap_or(Page::SpawnerFolders));
                }
                Page::SpawnerFolders => self.back_to(Page::Vehicle),
                Page::SpawnerSearch => {
                    self.visit(Page::SpawnerFolders);
                    self.selected = SPAWNER_FOLDER_ROWS.len() - 1;
                }
                Page::Favourites => self.visit(Page::Main),
                Page::Search => {
                    let origin = std::mem::take(&mut self.search_origin);
                    self.visit(origin.page);
                    self.selected = origin.row;
                    self.apex.restore = origin.apex;
                    self.clamp_selection(catalog, scripts);
                }
                Page::SpawnerCars
                | Page::SpawnerBikes
                | Page::SpawnerAircraft
                | Page::SpawnerSpecial => self.back_to(Page::SpawnerFolders),
                Page::SavedLocations => self.visit(Page::Teleport),
                Page::DeleteLocation => self.back_to(Page::Teleport),
                Page::WeaponLocker
                | Page::WeaponGrant
                | Page::AttachmentsAdd
                | Page::AttachmentsRemove
                | Page::Loadouts
                | Page::LoadoutDelete => self.back_to(Page::Weapons),
                Page::LandmarkTeleport => self.back_to(Page::Teleport),
                Page::WaypointManager => self.back_to(Page::Teleport),
                Page::WaypointPresets | Page::SavedWaypoints => self.back_to(Page::WaypointManager),
                Page::Relationship
                | Page::CriminalProfile
                | Page::Physique
                | Page::OfficialPhysique => self.back_to(Page::BodyStats),
                Page::Health | Page::Movement | Page::BodyStats | Page::Cash | Page::Wanted => {
                    self.back_to(Page::Player)
                }
                Page::WorldTime | Page::WorldWeather | Page::Population => {
                    self.back_to(Page::World)
                }
                Page::WeatherGroups => self.back_to(Page::WorldWeather),
                Page::WeatherGroup => self.visit(Page::WeatherGroups),
                _ => self.visit(Page::Main),
            },
            VK_LEFT | VK_RIGHT => {
                if let Some((_, Item::Selector(selector))) =
                    self.page.rows().get(self.selected).copied()
                {
                    self.adjust_selector(selector, if key == VK_RIGHT { 1 } else { -1 });
                }
            }
            VK_UP | VK_DOWN | VK_NEXT => {
                let count = self.count(catalog, scripts);
                if count != 0 {
                    self.selected = match key {
                        VK_UP => self.selected.checked_sub(1).unwrap_or(count - 1),
                        VK_DOWN => (self.selected + 1) % count,
                        _ => (self.selected + ROWS).min(count - 1),
                    };
                }
            }
            VK_PRIOR => self.selected = self.selected.saturating_sub(ROWS),
            VK_RETURN if !repeat && self.queued.is_none() => self.activate_selected(catalog),
            _ => {}
        }
    }

    fn activate_selected(&mut self, catalog: &VehicleCatalog) {
        let rows = self.page.rows();
        if let Some(&(_, item)) = rows.get(self.selected) {
            self.activate_item(item);
            return;
        }
        let index = self.selected - rows.len();
        match self.page {
            Page::ApexParts if self.apex_slots().get(index).is_some() => {
                self.status.clear();
                self.visit(Page::ApexSlot(index));
            }
            Page::ApexSlot(_) => {
                if let Some(slot) = self.apex_slot()
                    && let Some(part) = slot.parts.get(index)
                {
                    self.queued = Some(Request::InstallApexPart {
                        slot: slot.hash,
                        part: part.hash,
                    });
                }
            }
            Page::Spawner if self.pending.is_none() => {
                if let Some(index) = catalog.list(self.spawner_filter).entry_index(index) {
                    self.queued = Some(Request::Spawn(index));
                }
            }
            Page::SpawnerSearch if self.pending.is_none() => {
                if let Some(&index) = self.vehicle_matches.get(index) {
                    self.queued = Some(Request::Spawn(index));
                }
            }
            Page::Search => {
                if let Some(hit) = self.menu_matches.get(index).copied() {
                    self.visit(hit.page);
                    self.selected = hit.row;
                }
            }
            Page::WaypointPresets => {
                let [x, y, z] = waypoints::PRESETS[index].1;
                self.queued = Some(Request::Action(Action::PlaceWaypoint(Vec3::new(x, y, z))));
            }
            Page::LandmarkTeleport => {
                let [x, y, z] = waypoints::PRESETS[index].1;
                self.queued = Some(Request::Action(Action::Travel(Vec3::new(x, y, z))));
            }
            Page::SavedWaypoints => {
                self.queued = Some(Request::Action(Action::PlaceWaypoint(
                    self.saved_locations[index].pos,
                )));
            }
            Page::WeatherGroup => {
                let index = WEATHER_GROUPS[self.weather_group].1[index];
                self.queued = Some(Request::Action(Action::Weather(
                    pengvin_kit::WEATHERS[index],
                )));
            }
            Page::SavedLocations => {
                self.queued = Some(Request::Action(Action::Travel(self.saved_locations[index].pos)));
            }
            Page::Favourites => {
                if let Some(favorite) = self.favorites.get(index).copied()
                    && let Some((_, item)) = favorite
                        .page
                        .rows()
                        .iter()
                        .find(|(label, _)| *label == favorite.label)
                        .copied()
                {
                    self.activate_item(item);
                }
            }
            Page::Physique => {
                self.queued = Some(Request::Action(Action::ApplyPhysique(index)));
            }
            Page::WeaponLocker => {
                if let Some(weapon) = self.owned_weapons.get(index) {
                    self.queued = Some(Request::Action(Action::EquipWeapon(weapon.hash)));
                }
            }
            Page::WeaponGrant => {
                if let Some(weapon) = self.weapons.get(index) {
                    self.queued = Some(Request::Action(Action::GrantWeapon(weapon.hash)));
                }
            }
            Page::AttachmentsAdd | Page::AttachmentsRemove => {
                if let Some(component) = self.attachments.get(index) {
                    self.queued = Some(Request::Action(Action::SetAttachment(
                        component.hash,
                        self.page == Page::AttachmentsRemove,
                    )));
                }
            }
            Page::Loadouts => self.queued = Some(Request::Action(Action::ApplyLoadout(index))),
            Page::LoadoutDelete if index < self.loadouts.len() => {
                self.queued = Some(Request::Action(Action::DeleteLoadout(index)));
            }
            Page::OfficialPhysique => {
                self.queued = Some(Request::Action(Action::ApplyOfficialPhysique(index)));
            }
            Page::DeleteLocation if index < self.saved_locations.len() => {
                self.queued = Some(Request::DeleteLocation(index));
            }
            Page::Scripts => self.queued = Some(Request::RunScript(index)),
            _ => {}
        }
    }

    fn activate_item(&mut self, item: Item) {
        match item {
            Item::Page(page) => self.visit(page),
            Item::Request(request) => self.queued = Some(request),
            Item::Action(action) => self.queued = Some(Request::Action(action)),
            Item::Prompt(kind) => {
                self.prompt = Some(Prompt {
                    kind,
                    buffer: String::new(),
                });
            }
            Item::SpawnerFilter(filter) => {
                self.spawner_filter = filter;
                self.spawner_parent = Some(self.page);
                self.visit(Page::Spawner);
            }
            Item::WeatherGroup(index) => {
                self.weather_group = index;
                self.visit(Page::WeatherGroup);
            }
            Item::Selector(_) => {}
            Item::KarmaAction(action) => {
                let target = self.karma_target();
                let action = match action {
                    KarmaAction::Read => Action::ReadKarma(target),
                    KarmaAction::Clear => Action::ClearIrredeemable(target),
                    KarmaAction::Lock => Action::ToggleKarmaLock(target),
                    KarmaAction::ResetHistory => Action::ResetHistory(target),
                };
                self.queued = Some(Request::Action(action));
            }
            Item::CashAction(op) => {
                let amount = self.selected_cash_amount();
                let action = match op {
                    CashOp::AddPocket => Action::AddPocket(amount),
                    CashOp::RemovePocket => Action::RemovePocket(amount),
                    CashOp::ZeroPocket => Action::ZeroPocket,
                    CashOp::AddBuckMe => Action::AddBuckMe(amount),
                    CashOp::RemoveBuckMe => Action::RemoveBuckMe(amount),
                    CashOp::ZeroBuckMe => Action::ZeroBuckMe,
                };
                self.queued = Some(Request::Action(action));
            }
            Item::ApplyClock => {
                self.queued = Some(Request::Action(Action::SetTime(
                    u32::from(self.selectors.clock_hour),
                    u32::from(self.selectors.clock_minute),
                    0,
                )));
            }
            Item::ApplySelector(selector) => {
                let action = match selector {
                    Selector::KarmaTier => {
                        Action::SetKarmaTier(self.karma_target(), self.selectors.karma_tier as i32)
                    }
                    Selector::KarmaScore => {
                        Action::SetKarmaScore(self.karma_target(), self.selectors.karma_score)
                    }
                    Selector::KarmaTarget => Action::ReadKarma(self.karma_target()),
                    Selector::RelationshipPoints => {
                        Action::SetRelationship(self.selectors.relationship_points)
                    }
                    Selector::WantedLevel => Action::SetWanted(self.selectors.wanted_level),
                    Selector::PedDensity => Action::SetDensity(
                        world_ops::Density::Peds,
                        f32::from(self.selectors.density[0]) / 100.0,
                    ),
                    Selector::TrafficDensity => Action::SetDensity(
                        world_ops::Density::Traffic,
                        f32::from(self.selectors.density[1]) / 100.0,
                    ),
                    Selector::CashAmount | Selector::ClockHour | Selector::ClockMinute => return,
                };
                self.queued = Some(Request::Action(action));
            }
        }
    }

    fn show_notice(&mut self, text: String, milliseconds: u64) {
        self.notice = Some(Notice {
            text,
            until: Instant::now() + Duration::from_millis(milliseconds),
        });
    }

    fn report(&mut self, status: impl Into<String>) {
        self.pending = None;
        self.seat = None;
        self.seat_ready = false;
        self.seat_unavailable = false;
        self.status = status.into();
    }

    fn expire_notice(&mut self, now: Instant) {
        if self
            .notice
            .as_ref()
            .is_some_and(|notice| now >= notice.until)
        {
            self.notice = None;
        }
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
                self.report("Spawned; this build did not expose the vehicle pool");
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
    catalog: VehicleCatalog,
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
        let placement = Placement::for_vehicle(vehicle);
        let (target, heading) = placement.target(game, self.host.natives(), player, vehicle)?;
        {
            let road = placement == Placement::Road;
            let seat_player = self.seat_in_spawn.get() && placement.can_seat();
            let identify = seat_player
                || entry.options.has_settings(road)
                || (road && entry.options.disable_tracker == Some(true));
            let snapshot = identify
                .then(|| spawn_seat::Snapshot::take(self.host, player, vehicle.key, target))
                .flatten();
            let mut menu = self.menu.lock().unwrap();
            menu.seat_unavailable = identify && snapshot.is_none();
            menu.seat = snapshot.map(|snapshot| SpawnFollowup {
                snapshot,
                options: entry.options,
                seat_player,
                road,
            });
        }
        let order = format!(
            "{} {} {} {} {heading}",
            vehicle.key, target.x, target.y, target.z
        );
        self.host
            .events()
            .emit(SPAWN, &order, 0)
            .then_some(())
            .ok_or("Vehicle spawn service refused the request")
    }
}

impl Menyoo {
    fn navigate_menu(&self, menu: &mut Menu, key: u8, repeat: bool) {
        menu.navigate(key, repeat, &self.catalog, self.scripts.len());
        if !menu.open {
            menu.close(self.host);
        } else if menu.prompt.is_some() {
            self.host.input_ext().set_want_text(true);
        }
    }

    fn update_apex_parts(
        &self,
        workshop: &mut vehicle_parts::Workshop,
        vehicle: Result<Vehicle, &'static str>,
        request: Option<Request>,
    ) {
        let mut menu = self.menu.lock().unwrap();
        if !menu.open || !menu.page.is_apex() {
            return;
        }

        let rescan = matches!(request, Some(Request::RescanApexParts));
        let vehicle = match vehicle {
            Ok(vehicle) => vehicle,
            Err(message) => {
                let unavailable = Some(Err(message));
                if menu.apex.vehicle != unavailable || rescan {
                    menu.visit(Page::ApexParts);
                    menu.apex = ApexPartsMenu {
                        vehicle: unavailable,
                        ..ApexPartsMenu::default()
                    };
                    menu.status = message.into();
                }
                return;
            }
        };

        let identity = Some(Ok(vehicle.cells()));
        if menu.apex.vehicle != identity || rescan {
            let changed = matches!(menu.apex.vehicle, Some(Ok(_))) && menu.apex.vehicle != identity;
            let restore = menu.apex.restore.take();
            menu.visit(Page::ApexParts);
            menu.apex = ApexPartsMenu {
                vehicle: identity,
                ..ApexPartsMenu::default()
            };
            drop(menu);
            let garage = workshop.scan(self.host, vehicle);
            let mut menu = self.menu.lock().unwrap();
            if !menu.open || menu.page != Page::ApexParts || menu.apex.vehicle != identity {
                return;
            }
            match garage {
                Ok(garage) => {
                    menu.status = if garage.slots.is_empty() {
                        "No Apex slots for this vehicle"
                    } else if changed {
                        "Vehicle changed. Select a slot again"
                    } else {
                        "Select a slot to view its parts"
                    }
                    .into();
                    if let Some(selection) = restore {
                        menu.restore_apex_selection(selection, &garage);
                    }
                    menu.apex.garage = Some(Arc::new(garage));
                }
                Err(message) => menu.status = message.into(),
            }
            // Do not replay an old selection against the replacement vehicle.
            return;
        }

        let Some(slot_hash) = menu.apex_slot().map(|slot| slot.hash) else {
            return;
        };
        let install = match request {
            Some(Request::InstallApexPart { slot, part }) if slot == slot_hash => {
                menu.apex.garage.as_ref().map(|garage| (Arc::clone(garage), part))
            }
            _ => None,
        };
        let page = menu.page;
        drop(menu);
        let status = install.map(|(garage, part)| {
            workshop
                .install(self.host, vehicle, &garage, slot_hash, part)
                .unwrap_or_else(|message| message)
        });
        let equipped = vehicle_parts::equipped(self.host, vehicle, slot_hash);
        let mut menu = self.menu.lock().unwrap();
        if menu.open && menu.page == page && menu.apex.vehicle == identity {
            if let Some(status) = status {
                menu.status = status.into();
            }
            menu.apex.equipped = equipped;
        }
    }

    fn replace_list<T>(&self, list: Vec<T>, field: impl FnOnce(&mut Menu) -> &mut Vec<T>) {
        let mut menu = self.menu.lock().unwrap();
        *field(&mut menu) = list;
        menu.clamp_selection(&self.catalog, self.scripts.len());
    }

    fn toggle_favorite(&self) {
        let mut menu = self.menu.lock().unwrap();
        if menu.favorites_load_failed {
            menu.status = format!("Favorites not saved: {FAVORITES_FILE} could not be loaded");
            return;
        }
        let (remove, add) = if menu.page == Page::Favourites {
            if menu.favorites.is_empty() {
                menu.status = "No favorites yet - press Tab on a menu option".into();
                return;
            }
            (Some(menu.selected), None)
        } else {
            let page = menu.page;
            let Some(&(label, _)) = page
                .rows()
                .get(menu.selected)
                .filter(|&&(_, item)| pinnable_item(item))
            else {
                menu.status = "This row cannot be pinned".into();
                return;
            };
            if let Some(index) = menu
                .favorites
                .iter()
                .position(|favorite| favorite.page == page && favorite.label == label)
            {
                (Some(index), None)
            } else if menu.favorites.len() >= MAX_FAVORITES {
                menu.status = format!("Favorites limit reached ({MAX_FAVORITES})");
                return;
            } else {
                (None, Some(Favorite { page, label }))
            }
        };

        let path = Path::new(self.host.data_dir()).join(FAVORITES_FILE);
        let next = menu
            .favorites
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(index, favorite)| (Some(index) != remove).then_some(favorite))
            .chain(add);
        if let Err(err) = save_favorites(&path, next) {
            menu.status = format!("Couldn't save favorites: {err}");
            return;
        }
        if let Some(index) = remove {
            let removed = menu.favorites.remove(index);
            if menu.page == Page::Favourites {
                menu.selected = index.min(menu.favorites.len().saturating_sub(1));
            }
            menu.status = format!("Unpinned {}", removed.label);
        } else if let Some(favorite) = add {
            menu.favorites.push(favorite);
            menu.status = format!("Pinned {}", favorite.label);
        }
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
        let saved_len = entries.len();
        entries.extend(VEHICLES.iter().map(|vehicle| Entry {
            label: vehicle.name.into(),
            vehicle,
            options: preset::VehicleOptions::default(),
        }));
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
        let favorites_path = Path::new(host.data_dir()).join(FAVORITES_FILE);
        let (favorites, favorites_load_failed) = match load_favorites(&favorites_path) {
            Ok(favorites) => (favorites, false),
            Err(err) => {
                host.log(
                    LogLevel::Warn,
                    &format!("{}: {err}", favorites_path.display()),
                );
                (Vec::new(), true)
            }
        };
        let loadouts = weapon_ops::list_loadouts(&Path::new(host.data_dir()).join("Weapons"))
            .unwrap_or_default();
        let menu = Arc::new(Mutex::new(Menu {
            saved_locations,
            favorites,
            favorites_load_failed,
            loadouts,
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
        let waypoint_menu = Arc::clone(&menu);
        host.hotkey("menyoo-teleport-waypoint", "Teleport to Waypoint")
            .key(VK_F6)
            .on_press(move || {
                let mut menu = waypoint_menu.lock().unwrap();
                if menu.prompt.is_none() && menu.queued.is_none() && host.input().window_focused() {
                    menu.queued = Some(Request::Action(Action::Waypoint));
                }
            })?;
        let forward_menu = Arc::clone(&menu);
        host.hotkey("menyoo-teleport-forward", "Teleport Forward")
            .description("Warp 5 metres ahead along your facing heading")
            .key(VK_T)
            .alt()
            .on_press(move || {
                let mut menu = forward_menu.lock().unwrap();
                if menu.prompt.is_none() && menu.queued.is_none() && host.input().window_focused() {
                    menu.queued = Some(Request::Action(Action::TeleportForward));
                }
            })?;
        let heal_menu = Arc::clone(&menu);
        host.hotkey("menyoo-quick-heal", "Quick Heal")
            .description("Refill player health, armor and stamina")
            .key(VK_H)
            .alt()
            .on_press(move || {
                let mut menu = heal_menu.lock().unwrap();
                if menu.prompt.is_none() && menu.queued.is_none() && host.input().window_focused() {
                    menu.queued = Some(Request::Action(Action::QuickHeal));
                }
            })?;
        let bullet_menu = Arc::clone(&menu);
        host.hotkey("menyoo-bullet-time", "Toggle Bullet Time")
            .description("Toggle 0.35x slow motion")
            .key(VK_B)
            .alt()
            .on_press(move || {
                let mut menu = bullet_menu.lock().unwrap();
                if menu.prompt.is_none() && menu.queued.is_none() && host.input().window_focused() {
                    menu.queued = Some(Request::Action(Action::ToggleBulletTime));
                }
            })?;
        Ok(Self {
            host,
            catalog: VehicleCatalog::new(entries, saved_len),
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
        let (request, open_page, page_changed, seat) = {
            let mut menu = self.menu.lock().unwrap();
            if menu.open {
                let input = self.host.input();
                if !input.window_focused() {
                    menu.close(self.host);
                } else if !self.passthrough.get() {
                    input.block_title(BLOCK_KEYBOARD | BLOCK_MOUSE | BLOCK_ALL_PAD);
                }
            }
            let now = Instant::now();
            menu.expire_notice(now);
            menu.expire_spawn_reply(now);
            menu.drain_prompt_text(self.host);
            let request = menu.queued.take();
            if !menu.open || menu.page != Page::Cash {
                menu.cash_poll = None;
                menu.cash_balances = None;
            }
            if matches!(request, Some(Request::Spawn(_))) {
                menu.pending = Some(now);
                menu.status = "Waiting for PengVIn to spawn the vehicle...".into();
            }
            let open_page = menu.open.then_some(menu.page);
            let page_changed = !matches!(request, Some(Request::DeleteLocation(_)))
                && std::mem::replace(&mut menu.observed_page, open_page) != open_page;
            (
                request,
                open_page,
                page_changed,
                if std::mem::take(&mut menu.seat_ready) {
                    menu.seat.take()
                } else {
                    None
                },
            )
        };
        if let Some(Request::DeleteLocation(index)) = request {
            let path = Path::new(self.host.data_dir()).join("Favourites.ini");
            let mut menu = self.menu.lock().unwrap();
            if let Some(location) = menu.saved_locations.get(index) {
                let deletion = locations::delete(&path, location);
                menu.status = match deletion.and_then(|()| locations::load(&path)) {
                    Ok(updated) => {
                        let message = format!("Deleted {}", location.name);
                        menu.saved_locations = updated;
                        menu.selected = index.min(menu.saved_locations.len().saturating_sub(1));
                        message
                    }
                    Err(err) => format!("Couldn't delete saved location: {err}"),
                };
            }
            return;
        }
        if let Some(Request::Spawn(index)) = request {
            // The host may deliver a result synchronously. Do not hold the menu lock.
            if let Err(err) = self.dispatch(&self.catalog.entries[index], player_ready) {
                let mut menu = self.menu.lock().unwrap();
                if menu.pending.is_some() {
                    menu.report(err);
                }
            }
        }
        let mut runner = self.runner.lock().unwrap();
        let mut trainer = self.trainer.lock().unwrap();
        if !player_ready {
            trainer.apex.reset();
        }
        match request {
            Some(Request::RunScript(index)) => {
                trainer.cancel_macro_travel(self.host.natives());
                let program = &self.scripts[index];
                *runner = Some(macros::Runner::new(program));
                let mut menu = self.menu.lock().unwrap();
                menu.selected = 0;
                menu.status = format!("Running {} — Enter stops it", program.name);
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
        let needs_player = runner.is_some()
            || trainer.active()
            || seat.is_some()
            || weapon_ops::pending()
            || matches!(request, Some(Request::Action(_) | Request::SaveLocation))
            || open_page.is_some_and(Page::is_apex)
            || matches!(
                open_page,
                Some(
                    Page::Player
                        | Page::Health
                        | Page::Movement
                        | Page::Vehicle
                        | Page::Weapons
                        | Page::WeaponLocker
                        | Page::WeaponGrant
                        | Page::AttachmentsAdd
                        | Page::AttachmentsRemove
                        | Page::Loadouts
                        | Page::LoadoutDelete
                        | Page::Cash
                )
            );
        if !needs_player
            && open_page != Some(Page::WorldTime)
            && !matches!(request, Some(Request::SaveWaypoint))
        {
            if open_page == Some(Page::Relationship) {
                self.menu.lock().unwrap().relationship_locked = trainer.relationship_locked();
            }
            return;
        }
        let game = self.host.game();
        let ready = player_ready && !game.is_faded_out() && !game.is_switching_character();
        let player = (ready && needs_player)
            .then(|| game.player())
            .flatten()
            .filter(|ped| !ped.is_dead());
        let buffs_were_on = trainer.all_buffs();
        // Don't carry buffs into a new story session or onto a different or dead ped.
        // A screen fade alone just suspends refreshes.
        if buffs_were_on && (!player_ready || ready) {
            trainer.retain_buffs_for(player);
        }
        let natives = self.host.natives();
        if let Some(status) = trainer.poll_wanted(player, dt) {
            self.menu.lock().unwrap().status = status;
        }
        if ready && let Some(result) = trainer.confirm_tracker(natives, dt) {
            self.menu.lock().unwrap().status = result.into();
        }
        let cash_result = trainer.poll_cash(self.host, player.is_some());
        let cash_settled = cash_result.is_some();
        if let Some(result) = cash_result {
            let mut menu = self.menu.lock().unwrap();
            if open_page == Some(Page::Cash) {
                menu.status = result;
            } else {
                menu.show_notice(result, 5000);
            }
        }
        if let Some(SpawnFollowup {
            snapshot,
            options,
            seat_player,
            road,
        }) = seat
        {
            let result = (|| {
                let player = player.ok_or("Spawned; player unavailable for identification")?;
                let spawn = snapshot.identify(self.host, player)?;
                let vehicle = spawn.cells();
                let applied = options.apply(natives, vehicle, road);
                if !applied {
                    self.host.log(
                        LogLevel::Warn,
                        "The game refused one or more vehicle preset settings",
                    );
                }
                let status = if seat_player {
                    spawn
                        .seat(self.host, player)
                        .map_or_else(|why| why, |()| "Driver seat requested")
                } else {
                    "Spawned"
                };
                let mut status = status.to_owned();
                if options.has_settings(road) {
                    status.push_str(if applied {
                        "; preset settings applied"
                    } else {
                        "; some preset settings were refused"
                    });
                }
                if road && options.disable_tracker.unwrap_or(seat_player) {
                    status.push_str("; ");
                    status.push_str(trainer.spawned_tracker(natives, vehicle));
                }
                Ok(status)
            })();
            self.menu
                .lock()
                .unwrap()
                .report(result.unwrap_or_else(str::to_owned));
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
            let notice = trainer.take_notice();
            if matches!(action, Action::QuickHeal | Action::ToggleBulletTime) {
                match &result {
                    Ok(message) => self.host.toast(message, 2500),
                    Err(why) => self.host.toast(why, 3000),
                }
            }
            let mut menu = self.menu.lock().unwrap();
            menu.status = result.unwrap_or_else(|why| why).into();
            if let Some(text) = notice {
                menu.show_notice(text, 5000);
            }
            if matches!(action, Action::SaveLoadout(_) | Action::DeleteLoadout(_)) {
                let dir = Path::new(self.host.data_dir()).join("Weapons");
                menu.loadouts = weapon_ops::list_loadouts(&dir).unwrap_or_default();
            }
        } else if !trainer.travel_active()
            && !trainer.paused()
            && let Some(player) = player
            && let Some(running) = runner.as_mut()
        {
            use macros::Poll;
            let end = match running.tick(dt) {
                Poll::Notify(message) => {
                    self.menu
                        .lock()
                        .unwrap()
                        .show_notice(message.to_owned(), 2500);
                    None
                }
                Poll::Action(action) => {
                    let result = trainer.run(self.host, game, player, action, ActionSource::Macro);
                    if let Some(text) = trainer.take_notice() {
                        self.menu.lock().unwrap().show_notice(text, 5000);
                    }
                    result.err().map(|why| format!("Script stopped: {why}"))
                }
                Poll::Waiting => None,
                Poll::Done => Some("Script completed".into()),
            };
            if let Some(status) = end {
                *runner = None;
                self.menu.lock().unwrap().status = status;
            }
        }
        if open_page == Some(Page::Cash) {
            let mut menu = self.menu.lock().unwrap();
            if let Some(player) = player {
                let cells = player.cells();
                let (last, remaining) = menu.cash_poll.get_or_insert((cells, 0.0));
                *remaining -= dt.max(0.0);
                if *last != cells
                    || *remaining <= 0.0
                    || cash_settled
                    || matches!(
                        request,
                        Some(Request::Action(
                            Action::RefreshCash
                                | Action::AddPocket(_)
                                | Action::RemovePocket(_)
                                | Action::ZeroPocket
                                | Action::AddBuckMe(_)
                                | Action::RemoveBuckMe(_)
                                | Action::ZeroBuckMe
                        ))
                    )
                {
                    menu.cash_poll = Some((cells, CASH_REFRESH_SECONDS));
                    drop(menu);
                    let balances = cash::balances(self.host)
                        .map(|balances| (balances.pocket, balances.buckme))
                        .or_else(|_| {
                            stock_stats::cash(natives, player)
                                .map(|balances| (balances.pocket, balances.buckme))
                        });
                    self.menu.lock().unwrap().cash_balances = balances.ok();
                }
            } else {
                menu.cash_poll = None;
                menu.cash_balances = None;
            }
        }
        if let Err(error) = trainer.tick_world(self.host, player) {
            self.menu.lock().unwrap().status = error.into();
        }
        if ready
            && let Some(player) = player
            && let Err(error) = weapon_ops::tick(self.host, player)
        {
            self.menu.lock().unwrap().status = error.into();
        }
        let all_buffs = trainer.all_buffs();
        if all_buffs != buffs_were_on || open_page == Some(Page::World) {
            let mut menu = self.menu.lock().unwrap();
            menu.all_buffs = all_buffs;
            menu.paused = trainer.paused();
        }
        // Skip player writes while the title is loading or switching characters.
        if ready {
            trainer.maintain(self.host, natives, player, dt);
            if open_page.is_none()
                && let Some(player) = player
            {
                trainer.boost_swim(self.host, natives, player);
            }
        }
        if open_page == Some(Page::Player) {
            let invisible = player.and_then(|player| native_actions::invisible(natives, player));
            let mut menu = self.menu.lock().unwrap();
            menu.player_toggles = trainer.player_toggles();
            menu.invisible = invisible;
        }
        if open_page == Some(Page::Health) {
            let stamina = player.and_then(|player| {
                native_actions::ped_flag(natives, player, native_actions::INFINITE_STAMINA)
            });
            let unlimited_breath = player.and_then(|player| {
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
            menu.unlimited_breath = unlimited_breath;
            menu.disable_hunger = trainer.disable_hunger();
            menu.infinite_cores = trainer.infinite_cores();
            menu.individual_cores = trainer.individual_cores();
        }
        if open_page == Some(Page::Movement) {
            let mut movement = trainer.movement_toggles();
            if movement[4] != Some(true) {
                movement[4] = player
                    .and_then(|player| native_actions::drunk_level(natives, player))
                    .map(|level| level > 0);
            }
            self.menu.lock().unwrap().movement = movement;
        }
        if open_page == Some(Page::Relationship) {
            self.menu.lock().unwrap().relationship_locked = trainer.relationship_locked();
        }
        if open_page == Some(Page::Vehicle) {
            let vehicle = player.and_then(|player| player.vehicle());
            let tires =
                vehicle.and_then(|vehicle| preset::bulletproof_tires(natives, vehicle.cells()));
            let locked = vehicle.and_then(|vehicle| native_actions::doors_locked(natives, vehicle));
            let mut menu = self.menu.lock().unwrap();
            menu.tires = tires;
            menu.locked = locked;
        }
        if open_page.is_some_and(Page::is_apex) {
            let vehicle = if ready {
                player
                    .and_then(|ped| ped.vehicle())
                    .filter(|vehicle| vehicle.exists())
                    .ok_or("Get in a vehicle first")
            } else {
                Err("Wait until story mode is ready")
            };
            self.update_apex_parts(&mut trainer.apex, vehicle, request);
        }
        if open_page == Some(Page::WorldTime) {
            let frozen = ready
                .then(|| native_actions::clock_paused(natives))
                .flatten();
            let mut menu = self.menu.lock().unwrap();
            menu.clock_frozen = frozen;
            menu.bullet_time = trainer.bullet_time();
        }
        if page_changed && let Some(page) = open_page {
            match page {
                Page::WeaponLocker => {
                    let owned = player
                        .and_then(|player| weapon_ops::owned(self.host, player).ok())
                        .unwrap_or_default();
                    self.replace_list(owned, |menu| &mut menu.owned_weapons);
                }
                Page::WeaponGrant => {
                    let weapons = weapon_ops::catalog(self.host).unwrap_or_default();
                    self.replace_list(weapons, |menu| &mut menu.weapons);
                }
                Page::AttachmentsAdd | Page::AttachmentsRemove => {
                    let attachments = weapon_ops::attachments(self.host).unwrap_or_default();
                    self.replace_list(attachments, |menu| &mut menu.attachments);
                }
                Page::Loadouts | Page::LoadoutDelete => {
                    let dir = Path::new(self.host.data_dir()).join("Weapons");
                    let names = weapon_ops::list_loadouts(&dir).unwrap_or_default();
                    self.replace_list(names, |menu| &mut menu.loadouts);
                }
                _ => {}
            }
        }
        if open_page == Some(Page::Weapons) {
            let ammo = [false, true].map(|clip| {
                player.and_then(|ped| native_actions::ammo_enabled(natives, ped, clip))
            });
            self.menu.lock().unwrap().ammo_toggles = ammo;
        }
    }

    fn on_key(&self, vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
        let mut menu = self.menu.lock().unwrap();
        if menu.prompt.is_some() {
            if !down {
                return true;
            }
            match vk {
                VK_BACK => {
                    menu.drain_prompt_text(self.host);
                    if let Some(prompt) = menu.prompt.as_mut() {
                        prompt.buffer.pop();
                    }
                }
                VK_RETURN if repeats == 0 => menu.submit_prompt(self.host, &self.catalog),
                VK_ESCAPE if repeats == 0 => menu.cancel_prompt(self.host),
                _ => {}
            }
            return true;
        }
        if menu.open && vk == VK_F && modifiers == MOD_CTRL {
            if down && repeats == 0 {
                menu.activate_item(Item::Prompt(PromptKind::MenuSearch));
                self.host.input_ext().set_want_text(true);
            }
            return true;
        }
        if down && repeats == 0 && modifiers & MOD_ALT != 0 {
            let action = match vk {
                VK_H => Some(Action::QuickHeal),
                VK_B => Some(Action::ToggleBulletTime),
                _ => None,
            };
            if let Some(action) = action {
                if menu.queued.is_none() {
                    menu.queued = Some(Request::Action(action));
                }
                return true;
            }
        }
        if !matches!(
            vk,
            VK_ESCAPE
                | VK_BACK
                | VK_UP
                | VK_DOWN
                | VK_LEFT
                | VK_RIGHT
                | VK_TAB
                | VK_PRIOR
                | VK_NEXT
                | VK_RETURN
        ) {
            return false;
        }
        if !menu.open || modifiers != 0 {
            return false;
        }
        if down {
            if vk == VK_TAB {
                drop(menu);
                self.toggle_favorite();
                return true;
            }
            self.navigate_menu(&mut menu, vk, repeats != 0);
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
        if menu.prompt.is_some() {
            if pressed & PAD_B != 0 {
                menu.cancel_prompt(self.host);
            } else if pressed & PAD_A != 0 {
                menu.submit_prompt(self.host, &self.catalog);
            }
            return PAD_NAV_MASK | PAD_PAGING | PAD_Y;
        }
        if pressed & PAD_Y != 0 {
            drop(menu);
            self.toggle_favorite();
            return PAD_NAV_MASK | PAD_PAGING | PAD_Y;
        }
        for (button, key) in [
            (PAD_B, VK_BACK),
            (PAD_A, VK_RETURN),
            (PAD_DPAD_UP, VK_UP),
            (PAD_DPAD_DOWN, VK_DOWN),
            (PAD_DPAD_LEFT, VK_LEFT),
            (PAD_DPAD_RIGHT, VK_RIGHT),
            (PAD_LEFT_SHOULDER, VK_PRIOR),
            (PAD_RIGHT_SHOULDER, VK_NEXT),
        ] {
            if pressed & button != 0 {
                self.navigate_menu(&mut menu, key, false);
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
        let scale = (screen.width / 720.0)
            .min(screen.height / 420.0)
            .clamp(0.65, 2.0);
        let margin = 24.0 * scale;
        let x = margin;
        let y = margin;
        let width = (screen.width * 0.46)
            .max(500.0 * scale)
            .min(screen.width - margin * 2.0);
        let header_h = 62.0 * scale;
        let row_h = 30.0 * scale;
        let footer_h = 64.0 * scale;
        let first = (menu.selected / ROWS) * ROWS;
        let options = menu.page.rows();
        let apex_slot = menu.apex_slot();
        let spawner = (menu.page == Page::Spawner).then(|| self.catalog.list(menu.spawner_filter));
        let count = spawner.as_ref().map_or_else(
            || menu.count(&self.catalog, self.scripts.len()),
            VehicleList::len,
        );
        let end = (first + ROWS).min(count);
        let visible_rows = end.saturating_sub(first).max(1);
        let footer_y = y + header_h + 6.0 * scale + visible_rows as f32 * row_h;
        let panel_h = footer_y - y + footer_h;

        let (
            accent,
            header_top,
            header_bottom,
            selected_fill,
            text_main,
            text_muted,
            badge_on,
            badge_off,
            badge_unknown,
        ) = if self.theme.get() == 1 {
            (
                [0.96, 0.78, 0.34, 1.0],
                [0.42, 0.10, 0.27, 1.0],
                [0.24, 0.06, 0.16, 1.0],
                [0.25, 0.10, 0.19, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                [0.86, 0.80, 0.84, 1.0],
                [0.12, 0.40, 0.22, 1.0],
                [0.32, 0.28, 0.31, 1.0],
                [0.42, 0.29, 0.12, 1.0],
            )
        } else {
            (
                [0.34, 0.62, 1.0, 1.0],
                [0.16, 0.25, 0.52, 1.0],
                [0.09, 0.14, 0.30, 1.0],
                [0.16, 0.24, 0.42, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                [0.72, 0.77, 0.88, 1.0],
                [0.10, 0.38, 0.23, 1.0],
                [0.25, 0.28, 0.36, 1.0],
                [0.40, 0.29, 0.12, 1.0],
            )
        };

        // A soft shadow and rounded card keep the menu readable over bright and dark scenes.
        screen.rect(
            x + 2.0 * scale,
            y + 4.0 * scale,
            width,
            panel_h,
            [0.0, 0.0, 0.0, 0.38],
            11.0 * scale,
        );
        screen.rect(
            x,
            y,
            width,
            panel_h,
            [0.055, 0.065, 0.095, 0.97],
            10.0 * scale,
        );
        screen.rect(
            x + 1.0 * scale,
            y + 1.0 * scale,
            width - 2.0 * scale,
            header_h - 2.0 * scale,
            header_top,
            9.0 * scale,
        );
        screen.rect(
            x + 1.0 * scale,
            y + header_h * 0.55,
            width - 2.0 * scale,
            header_h * 0.45 - 1.0 * scale,
            header_bottom,
            0.0,
        );
        screen.outline(
            x,
            y,
            width,
            panel_h,
            [accent[0], accent[1], accent[2], 0.42],
            10.0 * scale,
            1.2 * scale,
        );
        screen.line(
            x + 1.0 * scale,
            y + header_h,
            x + width - 1.0 * scale,
            y + header_h,
            [accent[0], accent[1], accent[2], 0.65],
            1.0 * scale,
        );
        screen.line(
            x + 1.0 * scale,
            footer_y,
            x + width - 1.0 * scale,
            footer_y,
            [0.55, 0.62, 0.78, 0.30],
            1.0 * scale,
        );
        screen.push_clip(x, y, width, panel_h);

        let left = x + 18.0 * scale;
        let text = |x, y, label: &str, size, color, align| {
            screen.text(x, y, label, size * scale, color, align)
        };
        text(left, y + 8.0 * scale, "MENYOO", 1.25, [1.0; 4], 0);
        text(
            left,
            y + 34.0 * scale,
            apex_slot.map_or_else(|| menu.page.title(), |slot| slot.label.as_str()),
            0.78,
            [0.86, 0.91, 1.0, 1.0],
            0,
        );
        if count > 0 {
            text(
                x + width - 18.0 * scale,
                y + 34.0 * scale,
                &format!("{} / {}", menu.selected + 1, count),
                0.78,
                [0.86, 0.91, 1.0, 1.0],
                2,
            );
        }

        for (row, index) in (first..end).enumerate() {
            let search_hit = (menu.page == Page::Search).then(|| menu.menu_matches[index]);
            let cash_label = if menu.page == Page::Cash {
                let amount = format_money(menu.selected_cash_amount());
                Some(match index {
                    0 => match menu.cash_balances {
                        Some((pocket, buckme)) => {
                            format!("Refresh: Pocket ${} | BuckMe ${}", pocket, buckme)
                        }
                        None => "Refresh: show current balances".into(),
                    },
                    1 => "Amount (Pocket & BuckMe)".into(),
                    2 => format!("Pocket Cash: Add +{amount}"),
                    3 => format!("Pocket Cash: Remove -{amount}"),
                    4 => "Pocket Cash: Set to $0".into(),
                    5 => format!("BuckMe: Add +{amount}"),
                    6 => format!("BuckMe: Remove -{amount}"),
                    7 => "BuckMe: Set to $0".into(),
                    _ => String::new(),
                })
            } else {
                None
            };
            let label = if let Some(hit) = search_hit {
                hit.page.rows()[hit.row].0
            } else if let Some(label) = cash_label.as_deref() {
                label
            } else if let Some(&(label, _)) = options.get(index) {
                label
            } else {
                let index = index - options.len();
                match menu.page {
                    Page::ApexParts => menu.apex_slots()[index].label.as_str(),
                    Page::ApexSlot(_) => apex_slot
                        .and_then(|slot| slot.parts.get(index))
                        .map_or("No parts available", |part| part.label.as_str()),
                    Page::SpawnerSearch => menu
                        .vehicle_matches
                        .get(index)
                        .map_or("No matching vehicles", |&index| {
                            self.catalog.entries[index].label.as_ref()
                        }),
                    Page::Spawner => spawner
                        .as_ref()
                        .and_then(|list| list.entry_index(index))
                        .map(|entry| self.catalog.entries[entry].label.as_ref())
                        .unwrap_or(""),
                    Page::Scripts => self.scripts[index].name.as_str(),
                    Page::SavedLocations | Page::SavedWaypoints => {
                        menu.saved_locations[index].name.as_str()
                    }
                    Page::DeleteLocation => menu
                        .saved_locations
                        .get(index)
                        .map_or("No saved locations", |location| location.name.as_str()),
                    Page::Physique => body::PRESET_LABELS[index],
                    Page::OfficialPhysique => body::OFFICIAL_PRESET_LABELS[index],
                    Page::WeaponLocker => menu
                        .owned_weapons
                        .get(index)
                        .map_or("No owned weapons", |weapon| weapon.name.as_str()),
                    Page::WeaponGrant => menu
                        .weapons
                        .get(index)
                        .map_or("No weapons available", |weapon| weapon.name.as_str()),
                    Page::AttachmentsAdd | Page::AttachmentsRemove => menu
                        .attachments
                        .get(index)
                        .map_or("No components available", |component| {
                            component.name.as_str()
                        }),
                    Page::Loadouts => &menu.loadouts[index],
                    Page::LoadoutDelete => menu
                        .loadouts
                        .get(index)
                        .map_or("No saved loadouts", String::as_str),
                    Page::WaypointPresets | Page::LandmarkTeleport => waypoints::PRESETS[index].0,
                    Page::Favourites if menu.favorites.is_empty() => {
                        "No favorites yet - press Tab on a menu option"
                    }
                    Page::Favourites => menu.favorites[index].label,
                    Page::WeatherGroup => {
                        pengvin_kit::WEATHERS[WEATHER_GROUPS[menu.weather_group].1[index]]
                    }
                    _ => unreachable!("non-list page with an index past its fixed rows"),
                }
            };
            let top = y + header_h + 6.0 * scale + row as f32 * row_h;
            let selected = index == menu.selected;
            if selected {
                screen.rect(
                    x + 7.0 * scale,
                    top + 2.0 * scale,
                    width - 14.0 * scale,
                    row_h - 4.0 * scale,
                    selected_fill,
                    5.0 * scale,
                );
                screen.rect(
                    x + 7.0 * scale,
                    top + 5.0 * scale,
                    3.0 * scale,
                    row_h - 10.0 * scale,
                    accent,
                    1.5 * scale,
                );
            }
            let label_x = left + if selected { 5.0 * scale } else { 0.0 };
            let apex_slot_row = menu.page == Page::ApexParts && index >= options.len();
            let equipped = apex_slot
                .and_then(|slot| slot.parts.get(index))
                .is_some_and(|part| menu.apex.equipped == Some(part.hash));
            if let Some(hit) = search_hit {
                let context = hit.page.title();
                let right = x + width - 18.0 * scale;
                let label_width = right - label_x - screen.measure(context, 0.72 * scale).0
                    - 12.0 * scale;
                text(right, top + 7.0 * scale, context, 0.72, text_muted, 2);
                screen.push_clip(label_x, top, label_width.max(0.0), row_h);
            } else if apex_slot_row || equipped {
                let reserved = if equipped { 104.0 } else { 36.0 };
                let label_width = x + width - label_x - reserved * scale;
                screen.push_clip(label_x, top, label_width.max(0.0), row_h);
            }
            text(label_x, top + 6.0 * scale, label, 0.95, text_main, 0);
            if search_hit.is_some() || apex_slot_row || equipped {
                screen.pop_clip();
            }
            let right_arrow = apex_slot_row
                || matches!(
                    options.get(index),
                    Some((_, Item::Page(_) | Item::SpawnerFilter(_)))
                );
            if right_arrow {
                text(
                    x + width - 17.0 * scale,
                    top + 6.0 * scale,
                    ">",
                    0.95,
                    if selected { accent } else { text_muted },
                    2,
                );
            }
            if let Some((_, Item::Selector(selector))) = options.get(index) {
                let value = menu.selector_value(*selector);
                let display = format!("< {value} >");
                text(
                    x + width - 18.0 * scale,
                    top + 6.0 * scale,
                    &display,
                    0.78,
                    if selected { accent } else { text_muted },
                    2,
                );
            }
            let badge = if equipped {
                Some(("Equipped", badge_on, 80.0))
            } else {
                options
                    .get(index)
                    .and_then(|(_, item)| menu.toggle_indicator(*item))
                    .map(|value| match value {
                        Some(true) => ("ON", badge_on, 48.0),
                        Some(false) => ("OFF", badge_off, 48.0),
                        None => ("?", badge_unknown, 48.0),
                    })
            };
            if let Some((word, fill, badge_width)) = badge {
                let badge = x + width - (badge_width + 16.0) * scale;
                screen.rect(
                    badge,
                    top + 4.0 * scale,
                    badge_width * scale,
                    20.0 * scale,
                    fill,
                    10.0 * scale,
                );
                text(
                    badge + badge_width * 0.5 * scale,
                    top + 7.0 * scale,
                    word,
                    0.68,
                    [1.0; 4],
                    1,
                );
            }
        }
        let prompt_status = menu
            .prompt
            .as_ref()
            .map(|prompt| format!("{}: {}_", prompt.kind.label(), prompt.buffer));
        let status = prompt_status.as_deref().unwrap_or_else(|| {
            if menu.page == Page::Search && menu.status.is_empty() {
                if count == 0 {
                    "No matching menu options"
                } else {
                    "Select a result to jump to its menu option"
                }
            } else {
                &menu.status
            }
        });
        text(
            left,
            footer_y + 10.0 * scale,
            status,
            0.78,
            [0.94, 0.96, 1.0, 1.0],
            0,
        );
        text(
            left,
            footer_y + 35.0 * scale,
            if menu.prompt.is_some() {
                "Enter/A: Apply  Back: Erase  Esc/B: Cancel"
            } else if menu.page == Page::Search {
                "Enter/A: Go to option  Ctrl+F: New search  Back/B: Back"
            } else if matches!(menu.page, Page::ApexSlot(_)) {
                "Enter/A: Install  Back/B: Slots  Esc: Close"
            } else if menu.page == Page::ApexParts {
                "Enter/A: Select  Back/B: Vehicle  Esc: Close"
            } else {
                "Enter: Select  L/R: Change  Tab: Pin  Back: Back  Esc: Close"
            },
            0.68,
            text_muted,
            0,
        );
        screen.pop_clip();

        if let Some(notice) = &menu.notice
            && Instant::now() < notice.until
        {
            let text_scale = 0.78 * scale;
            let max_width = (width - 30.0 * scale).max(40.0);
            let lines = wrap_notice(&notice.text, max_width, |text| {
                screen.measure(text, text_scale).0
            });
            let line_h = 20.0 * scale;
            let padding = 12.0 * scale;
            let popup_h = padding * 2.0 + line_h * lines.len() as f32;
            let desired_y = y + panel_h + 8.0 * scale;
            let popup_y = desired_y.min((screen.height - popup_h - margin).max(margin));
            screen.rect(
                x + 2.0 * scale,
                popup_y + 3.0 * scale,
                width,
                popup_h,
                [0.0, 0.0, 0.0, 0.35],
                7.0 * scale,
            );
            screen.rect(
                x,
                popup_y,
                width,
                popup_h,
                [0.075, 0.09, 0.13, 0.97],
                7.0 * scale,
            );
            screen.outline(
                x,
                popup_y,
                width,
                popup_h,
                [accent[0], accent[1], accent[2], 0.38],
                7.0 * scale,
                1.0 * scale,
            );
            screen.rect(
                x,
                popup_y + 7.0 * scale,
                3.0 * scale,
                (popup_h - 14.0 * scale).max(0.0),
                accent,
                1.5 * scale,
            );
            screen.push_clip(x, popup_y, width, popup_h);
            for (index, line) in lines.iter().enumerate() {
                screen.text(
                    x + 14.0 * scale,
                    popup_y + padding + index as f32 * line_h,
                    line,
                    text_scale,
                    [0.94, 0.96, 1.0, 1.0],
                    0,
                );
            }
            screen.pop_clip();
        }
    }

    fn shutdown(&self) {
        let mut menu = self.menu.lock().unwrap();
        if menu.open {
            menu.close(self.host);
        }
        drop(menu);
        self.trainer.lock().unwrap().shutdown(self.host);
        weapon_ops::cancel();
    }
}

fn copy_coordinates(text: &str) -> Result<(), &'static str> {
    use std::process::{Command, Stdio};
    let error = "Could not copy coordinates to the desktop clipboard";
    // wl-copy uses the Wayland selection; xclip uses X11 when no Wayland session is present.
    let mut command = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        Command::new("wl-copy")
    } else if std::env::var_os("DISPLAY").is_some() {
        let mut command = Command::new("xclip");
        command.args(["-selection", "clipboard"]);
        command
    } else {
        return Err("No desktop clipboard is available");
    };
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Install wl-copy on Wayland or xclip on X11 to copy coordinates")?;
    let result = child
        .stdin
        .take()
        .expect("piped clipboard input")
        .write_all(text.as_bytes());
    let status = child.wait().map_err(|_| error)?;
    if result.is_err() || !status.success() {
        return Err(error);
    }
    Ok(())
}

fn pinnable_item(item: Item) -> bool {
    matches!(
        item,
        Item::Page(_)
            | Item::Action(_)
            | Item::Request(Request::SaveWaypoint)
            | Item::ApplySelector(_)
            | Item::KarmaAction(_)
            | Item::CashAction(_)
            | Item::ApplyClock
    )
}

fn load_favorites(path: &Path) -> io::Result<Vec<Favorite>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut raw = String::new();
    file.take(MAX_FAVORITES_BYTES + 1)
        .read_to_string(&mut raw)?;
    if raw.len() as u64 > MAX_FAVORITES_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "favorites exceed 32 KiB",
        ));
    }
    let mut favorites = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((page_title, label)) = line.split_once('\t') else {
            continue;
        };
        let Some(page) = Page::from_title(page_title.trim()) else {
            continue;
        };
        let label = match (page, label.trim()) {
            (Page::Vehicle, "Repair Vehicle" | "Clean Vehicle") => "Repair + Clean Vehicle",
            (Page::Health, "Never Drown" | "Infinite Breath") => "Unlimited Breath",
            (_, label) => label,
        };
        let Some(&(label, _)) = page
            .rows()
            .iter()
            .find(|&&(row, item)| row == label && pinnable_item(item))
        else {
            continue;
        };
        if favorites
            .iter()
            .any(|favorite: &Favorite| favorite.page == page && favorite.label == label)
        {
            continue;
        }
        favorites.push(Favorite { page, label });
        if favorites.len() >= MAX_FAVORITES {
            break;
        }
    }
    Ok(favorites)
}

fn save_favorites(path: &Path, favorites: impl Iterator<Item = Favorite>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from("# Menyoo for PengVIn Favourites (page<TAB>row)\n");
    for favorite in favorites {
        text.push_str(favorite.page.title());
        text.push('\t');
        text.push_str(favorite.label);
        text.push('\n');
    }

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let (temporary, mut file) = loop {
        let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temporary = path.with_extension(format!("tsv.{}.{serial}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    };
    let written = file.write_all(text.as_bytes());
    drop(file);
    let saved = written.and_then(|()| fs::rename(&temporary, path));
    if saved.is_err() {
        let _ = fs::remove_file(temporary);
    }
    saved
}

fn format_money(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if amount < 0 {
        format!("-${grouped}")
    } else {
        format!("${grouped}")
    }
}

fn wrap_notice(text: &str, max_width: f32, mut measure: impl FnMut(&str) -> f32) -> Vec<String> {
    const MAX_LINES: usize = 5;
    let mut lines = Vec::new();
    let mut current = String::new();
    'wrap: {
        for word in text.split_whitespace() {
            if current.is_empty() {
                if measure(word) <= max_width {
                    current.push_str(word);
                    continue;
                }
            } else {
                let candidate = format!("{current} {word}");
                if measure(&candidate) <= max_width {
                    current = candidate;
                    continue;
                }
                lines.push(std::mem::take(&mut current));
                if lines.len() == MAX_LINES {
                    break 'wrap;
                }
            }
            for ch in word.chars() {
                let previous_len = current.len();
                current.push(ch);
                if measure(&current) > max_width && previous_len != 0 {
                    current.truncate(previous_len);
                    lines.push(std::mem::take(&mut current));
                    if lines.len() == MAX_LINES {
                        break 'wrap;
                    }
                    current.push(ch);
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        return lines;
    }

    let last = lines
        .last_mut()
        .expect("overflow after five complete lines");
    last.push_str("...");
    while last.len() > 3 && measure(last) > max_width {
        last.truncate(last.len() - 3);
        last.pop();
        last.push_str("...");
    }
    lines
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
                scripts.join("Travel.ms"),
                "teleport 3000 4000 0\nset_time 12:00\n",
            )
            .unwrap();
            std::fs::write(
                scripts.join("Evening.ms"),
                "set_time 18:30\nwait 300\nset_time 23:15\nnotify Evening notice\n",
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
        for vk in [VK_F7, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        let draw = title.draw();
        let rows: Vec<_> = draw
            .texts()
            .iter()
            .copied()
            .filter(|text| matches!(*text, "Evening" | "Travel"))
            .collect();
        assert_eq!(rows, ["Evening", "Travel"]);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert_eq!(title.world().clock, [18, 30, 0]);
        title.wait(150);
        assert_eq!(title.world().clock, [18, 30, 0]);
        title.press(VK_RETURN);
        title.wait(450);
        assert_eq!(title.world().clock, [18, 30, 0]);
        assert!(title.draw().texts().contains(&"Script stopped"));
    }

    #[test]
    fn windows_favorites_teleport_and_new_saves_preserve_the_original_file() {
        let title = Title::start::<MenyooWithMacro>();
        no_world_raycast(&title);
        title.world().ground = Some(10.0);
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(title.world().player.position, [12.0, 34.0, 9.0]);
        title.press(VK_UP);
        title.press(VK_RETURN);
        let host = title.host();
        let path = Path::new(host.data_dir()).join("Favourites.ini");
        let stored = std::fs::read_to_string(&path).unwrap();
        assert!(stored.starts_with("[favourites]\nOld Pier = 12, 34, 9\n"));
        let places = locations::load(&path).unwrap();
        assert_eq!(places[1].name, "Saved Location 1");
        assert_eq!(places[1].pos, Vec3::new(12.0, 34.0, 9.0));
    }

    fn open_spawner(title: &Title) {
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
            VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
    }

    #[test]
    fn spawner_folders_group_stock_vehicles_by_class() {
        let title = Title::start::<Menyoo>();
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        let draw = title.draw();
        assert!(draw.texts().contains(&"Vehicle Categories"));
        assert!(draw.texts().contains(&"Cars & Trucks"));
        assert!(draw.texts().contains(&"Bikes & Off-Road"));
        assert!(draw.texts().contains(&"Aircraft & Boats"));
        assert!(draw.texts().contains(&"Special & Saved"));
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Sports Classics"));
        assert!(draw.texts().contains(&"Trucks & Utility"));
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Vehicle Spawner"));
        assert!(draw.texts().contains(&VEHICLES[6].name));
        assert!(!draw.texts().contains(&VEHICLES[0].name));
        title.press(VK_BACK);
        title.press(VK_BACK);
        title.press(VK_DOWN);
        title.press(VK_DOWN);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Emergency & Military"));
        assert!(draw.texts().contains(&"Saved Vehicles"));
        assert!(draw.texts().contains(&"All Vehicles"));
    }

    #[test]
    fn empty_spawner_filters_ignore_navigation_and_spawn() {
        let title = Title::start::<Menyoo>();
        title.world().ground = Some(0.0);
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        for vk in [VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        for vk in [VK_UP, VK_DOWN, VK_PRIOR, VK_NEXT, VK_RETURN] {
            title.press(vk);
        }
        for button in [
            PAD_DPAD_UP,
            PAD_DPAD_DOWN,
            PAD_LEFT_SHOULDER,
            PAD_RIGHT_SHOULDER,
            PAD_A,
        ] {
            title.press_pad(button);
        }
        let draw = title.draw();
        assert!(draw.texts().contains(&"Vehicle Spawner"));
        assert!(draw.texts().iter().all(|text| !text.contains(" / ")));
        assert!(title.take_sent().is_empty());
        title.press_pad(PAD_B);
        assert!(title.draw().texts().contains(&"Special & Saved"));
        for vk in [
            VK_DOWN, VK_DOWN, VK_RETURN, VK_BACK, VK_DOWN, VK_RETURN, VK_ESCAPE,
        ] {
            title.press(vk);
        }
        assert!(title.draw().texts().is_empty());
    }

    fn open_aircraft_filter(title: &Title, row: usize) {
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        for _ in 0..row {
            title.press(VK_DOWN);
        }
        title.press(VK_RETURN);
    }

    #[test]
    fn spawner_places_aircraft_on_level_ground_with_room() {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        const WATER: &str = "0x5D9D3FC0230C96F5";
        for (row, category) in [
            (1, VehicleCategory::Helicopters),
            (2, VehicleCategory::Planes),
        ] {
            let model = VEHICLES.iter().find(|v| v.category == category).unwrap();
            let title = Title::start::<Menyoo>();
            title.world().player.position = [100.0, 200.0, 11.0];
            title.world().ground = Some(10.0);
            let wet = Arc::new(AtomicBool::new(true));
            let read = Arc::clone(&wet);
            title.answer(WATER, move |args| {
                assert_eq!(args.len(), 3);
                if !read.load(Relaxed) {
                    return [0];
                }
                // SAFETY: the spawn probe supplied the live output cell for this fake native.
                unsafe { (args[2] as *mut f32).write(11.0) };
                [1]
            });
            title.answer("0x2FAB58182347222A", move |args| {
                assert_eq!(args[0], model.key);
                // SAFETY: both pointers are the native's writable aligned vector outputs.
                unsafe {
                    (args[1] as *mut [f32; 4]).write([-5.0, -15.0, -1.0, 0.0]);
                    (args[2] as *mut [f32; 4]).write([5.0, 15.0, 1.0, 0.0]);
                }
                []
            });
            open_aircraft_filter(&title, row);
            assert!(title.draw().texts().contains(&model.name));
            title.press(VK_RETURN);
            assert!(title.take_sent().is_empty());
            assert!(
                title
                    .draw()
                    .texts()
                    .contains(&"Face a wide, level stretch of dry ground for the aircraft")
            );
            wet.store(false, Relaxed);
            title.answer("0x9CE61954D5D63565", |args| {
                let x = f32::from_bits(args[0] as u32);
                let height = if x == 105.0 { 12.0 } else { 10.0 };
                // SAFETY: the SDK ground query supplied a writable height output.
                unsafe { (args[2] as *mut f32).write(height) };
                [1]
            });
            title.press(VK_RETURN);
            assert!(title.take_sent().is_empty());
            title.answer("0x9CE61954D5D63565", |args| {
                // SAFETY: the SDK ground query supplied a writable height output.
                unsafe { (args[2] as *mut f32).write(10.0) };
                [1]
            });
            title.press(VK_RETURN);
            assert_eq!(
                title.take_sent(),
                [(SPAWN.into(), format!("{} 100 220 11 0", model.key))]
            );
        }
    }

    #[test]
    fn spawner_requires_open_water_for_boats() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let model = VEHICLES
            .iter()
            .find(|v| v.category == VehicleCategory::Boats)
            .unwrap();
        let title = Title::start::<Menyoo>();
        title.world().player.position = [100.0, 200.0, 11.0];
        title.world().ground = Some(7.0);
        let surface = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&surface);
        title.answer("0x5D9D3FC0230C96F5", move |args| {
            assert_eq!(args.len(), 3);
            assert_eq!(f32::from_bits(args[0] as u32), 100.0);
            let y = f32::from_bits((args[0] >> 32) as u32);
            let height = read.load(Relaxed);
            if y < 218.0 || height == 0 {
                return [0];
            }
            // SAFETY: the spawn probe supplied the live output cell for this fake native.
            unsafe { (args[2] as *mut f32).write(f32::from_bits(height as u32)) };
            [1]
        });
        open_aircraft_filter(&title, 0);
        assert!(title.draw().texts().contains(&model.name));
        title.press(VK_RETURN);
        assert!(title.take_sent().is_empty());
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Face open water from shore or a dock")
        );
        surface.store(u64::from(7.2_f32.to_bits()), Relaxed);
        title.press(VK_RETURN);
        assert!(title.take_sent().is_empty());
        surface.store(u64::from(8.0_f32.to_bits()), Relaxed);
        title.press(VK_RETURN);
        assert_eq!(
            title.take_sent(),
            [(SPAWN.into(), format!("{} 100 218 8.3 0", model.key))]
        );
    }

    #[test]
    fn spawner_places_trailers_and_checks_track_before_rail_requests() {
        for (model, rail, distance) in [("traileradvert", false, 12), ("train", true, 18)] {
            let title = Title::start::<Menyoo>();
            title.world().player.position = [100.0, 200.0, 11.0];
            title.world().ground = Some(10.0);
            title.answer("0x4B42F2AA7A8534F5", |_| [0]);
            for vk in [
                VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN, VK_DOWN, VK_RETURN, VK_DOWN,
                VK_DOWN, VK_RETURN,
            ] {
                title.press(vk);
            }
            let model = pengvin_kit::pengvin_mod::vehicles::vehicle_by_model(model).unwrap();
            let offset = VEHICLES
                .iter()
                .filter(|v| {
                    matches!(
                        v.category,
                        VehicleCategory::Bicycles | VehicleCategory::TrailersTrains
                    )
                })
                .position(|v| v.key == model.key)
                .unwrap();
            for _ in 0..offset {
                title.press(VK_DOWN);
            }
            assert!(title.draw().texts().contains(&model.name));
            if rail {
                title.press(VK_RETURN);
                assert!(title.take_sent().is_empty());
                assert!(
                    title
                        .draw()
                        .texts()
                        .contains(&"Stand on a clear straight track and face along the rails")
                );
                title.answer("0x4B42F2AA7A8534F5", |args| {
                    assert_eq!(args, pengvin_test::PLAYER);
                    [1]
                });
            }
            title.press(VK_RETURN);
            assert_eq!(
                title.take_sent(),
                [(
                    SPAWN.into(),
                    format!("{} 100 {} 10.3 0", model.key, 200 + distance)
                )]
            );
            assert!(title.calls("0x61E3F9C208A4F29D").is_empty());
        }
    }

    struct MenyooWithPresets(Menyoo);

    impl NativeMod for MenyooWithPresets {
        const HAS_OVERLAY: bool = true;
        const HAS_KEY_LISTENER: bool = true;

        fn init(host: Host) -> Result<Self, String> {
            let dir = Path::new(host.data_dir()).join("Vehicles");
            std::fs::create_dir_all(&dir).unwrap();
            for name in ["Zebra", "Alpha"] {
                std::fs::write(
                    dir.join(format!("{name}.json")),
                    format!(
                        r#"{{"name":"{name}","model_name":"banshee","hash64":"0x4892be1f9e76de37"}}"#
                    ),
                )
                .unwrap();
            }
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
    fn preset_catalog_order_matches_spawn_selection() {
        let title = Title::start::<MenyooWithPresets>();
        title.world().player.position = [100.0, 200.0, 11.0];
        title.world().ground = Some(10.0);
        let preset_rows = |title: &Title| {
            let draw = title.draw();
            let texts = draw.texts();
            let alpha = texts
                .iter()
                .position(|&text| text == "Alpha [Bravado Banshee]");
            let zebra = texts
                .iter()
                .position(|&text| text == "Zebra [Bravado Banshee]");
            assert!(
                alpha.is_some() && zebra.is_some(),
                "missing preset rows: {texts:?}"
            );
            assert_eq!(zebra.unwrap(), alpha.unwrap() + 1);
            assert_eq!(texts[alpha.unwrap() - 1].split(" / ").next(), Some("1"));
        };
        open_spawner(&title);
        preset_rows(&title);
        assert!(title.draw().texts().contains(&VEHICLES[0].name));
        for vk in [VK_BACK, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        preset_rows(&title);
        assert!(title.draw().texts().contains(&"1 / 2"));
        for vk in [
            VK_BACK, VK_BACK, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        preset_rows(&title);
        for vk in [
            VK_BACK, VK_BACK, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_RETURN, VK_NEXT,
        ] {
            title.press(vk);
        }
        let stock = &VEHICLES[ROWS - 2];
        assert!(title.draw().texts().contains(&stock.name));
        title.press(VK_RETURN);
        assert_eq!(
            title.take_sent(),
            [(SPAWN.into(), format!("{} 100 206 10.3 0", stock.key))],
        );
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
    fn notice_wrapping_preserves_five_lines_and_bounds_overflow() {
        let width = |text: &str| text.chars().count() as f32;
        let exact = "abcd efgh ijkl mnop qrst";
        assert_eq!(
            wrap_notice(exact, 4.0, width),
            ["abcd", "efgh", "ijkl", "mnop", "qrst"]
        );
        assert_eq!(
            wrap_notice("abcd efgh ijkl mnop qrst uvw", 4.0, width),
            ["abcd", "efgh", "ijkl", "mnop", "q..."]
        );

        let word = "é".repeat(4_096);
        let mut full_words = 0;
        let mut scalar_candidates = 0;
        let lines = wrap_notice(&word, 4.0, |text| {
            if text == word {
                full_words += 1;
            } else if !text.ends_with("...") {
                scalar_candidates += 1;
            }
            width(text)
        });
        assert_eq!(lines, ["éééé", "éééé", "éééé", "éééé", "é..."]);
        assert_eq!((full_words, scalar_candidates), (1, 21));
        assert_eq!(wrap_notice("abcde fg", 4.0, width), ["abcd", "e fg"]);
        assert_eq!(wrap_notice("ab cd e", 4.0, width), ["ab", "cd e"]);
        assert_eq!(
            wrap_notice(
                "ab cd e",
                4.0,
                |text| text.chars().filter(|c| *c != ' ').count() as f32
            ),
            ["ab cd", "e"]
        );
    }

    #[test]
    fn notice_expires_while_menu_is_closed() {
        let until = Instant::now();
        let mut menu = Menu {
            notice: Some(Notice {
                text: "Evening notice".into(),
                until,
            }),
            ..Menu::default()
        };
        assert!(!menu.open);
        menu.expire_notice(until - Duration::from_millis(1));
        assert!(menu.notice.is_some());
        menu.expire_notice(until);
        assert!(menu.notice.is_none());

        let title = Title::start::<MenyooWithMacro>();
        for vk in [VK_F7, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN, VK_ESCAPE] {
            title.press(vk);
        }
        title.wait(450);
        assert!(title.draw().texts().is_empty());
        title.press(VK_F7);
        for (width, height) in [(1920, 1080), (640, 360)] {
            let draw = title.draw_at(width, height);
            assert!(draw.texts().contains(&"Evening notice"));
            assert!(draw.outside().is_empty());
        }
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
        title.press_pad(PAD_DPAD_DOWN);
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
            VK_F7, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN,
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
    fn fatigue_recovery_updates_only_the_selected_protagonist_and_live_attributes() {
        use std::cell::{Cell, RefCell};
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

        const BASE: usize = 0x0001_4000_0000;
        const ENTRY: usize = 0x0002_0000_0000;
        const FATIGUE: u64 = 1 << 10;
        const ALL: u64 = FATIGUE | (1 << 17) | (1 << 23);
        thread_local! {
            static KEY: Cell<u32> = const { Cell::new(0x257E_5BAC) };
            static STORY: RefCell<Vec<[u64; 3]>> = const { RefCell::new(Vec::new()) };
        }

        unsafe extern "C" fn read(address: usize, out: *mut u8, len: usize) -> bool {
            if address != ENTRY + 4 || len != 4 {
                return false;
            }
            let bytes = KEY.get().to_le_bytes();
            // SAFETY: the mock host was given a four-byte writable buffer.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, len) };
            true
        }

        unsafe extern "C" fn call(
            address: usize,
            args: *const u64,
            len: usize,
            result: *mut u64,
            _: *mut u32,
        ) -> bool {
            let value = match (address - BASE, len) {
                (0x00BF_0840, 0) => ENTRY as u64,
                (0x04C0_3DC0, 3) => {
                    // SAFETY: the mock host was given three readable argument cells.
                    let args = unsafe { std::slice::from_raw_parts(args, len) };
                    STORY.with_borrow_mut(|updates| updates.push(args.try_into().unwrap()));
                    0
                }
                _ => return false,
            };
            // SAFETY: the mock host was given a writable result cell.
            unsafe { result.write(value) };
            true
        }

        let title = Title::builder()
            .host(|host| {
                host.title_timestamp = 1_794_606_036;
                host.title_base = BASE;
                host.title_image_size = 0x04D0_0000;
                host.memory.read = read;
                host.memory.call_win64 = call;
            })
            .start::<Menyoo>();
        let live = Arc::new(AtomicU64::new(ALL));
        let reader = Arc::clone(&live);
        title.answer("0xD6FBF21F5B371DC1", move |args| {
            [if reader.load(Relaxed) & (1 << args[2]) != 0 {
                75
            } else {
                0
            }]
        });
        let writer = Arc::clone(&live);
        title.answer("0xA2B82B1AA25ED1FD", move |args| {
            assert_eq!(args[..2], pengvin_test::PLAYER);
            assert_eq!(args[3], 0);
            writer.fetch_and(!(1 << args[2]), Relaxed);
            []
        });
        title.answer("0x376D4AEC811ACEE7", |_| [0]);
        for clean in [
            "0x5A5BA7E8701DD98A",
            "0x597BAD5A9A7A26AA",
            "0x255BC181638DF889",
            "0xEBD9415696ACCF5C",
            "0xFDF5C2281251A7EC",
        ] {
            title.answer(clean, |_| []);
        }
        for vk in [
            VK_F7, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_UP, VK_UP,
            VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(live.load(Relaxed), ALL ^ FATIGUE);
        assert!(title.calls("0x5A5BA7E8701DD98A").is_empty());

        KEY.set(0x2FE5_AF54);
        live.store(ALL, Relaxed);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        assert_eq!(live.load(Relaxed), 0);
        assert_eq!(title.calls("0x5A5BA7E8701DD98A").len(), 1);
        assert_eq!(
            STORY.take(),
            [
                [0x257E_5BAC, 10, 0],
                [0x2FE5_AF54, 10, 0],
                [0x2FE5_AF54, 17, 0],
                [0x2FE5_AF54, 23, 0],
            ]
        );
    }

    const BUFF_NATIVES: [&str; 3] = [
        "0xB47AFE1F79A7F3AB",
        "0x5C7300FDB87C96D6",
        "0x21568C7116B0B85B",
    ];

    fn open_all_buffs(title: &Title) {
        title.answer("0x376D4AEC811ACEE7", |_| [0]);
        for native in BUFF_NATIVES {
            title.answer(native, |args| {
                let [a, b] = pengvin_test::PLAYER;
                assert_eq!(args, [a, b, 1, 1]);
                []
            });
        }
        title.press(VK_F7);
        search_menu(title, "all buffs");
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"All Buffs"));
    }

    fn assert_all_buffs_badge(title: &Title, badge: &str) {
        let draw = title.draw();
        let texts = draw.texts();
        assert!(
            texts.windows(2).any(|pair| pair == ["All Buffs", badge]),
            "expected All Buffs with badge {badge}: {texts:?}"
        );
    }

    #[test]
    fn all_buffs_refresh_past_the_old_timeout_until_toggled_off() {
        let title = Title::start::<Menyoo>();
        open_all_buffs(&title);
        let writes = || BUFF_NATIVES.map(|native| title.calls(native).len());

        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"All buffs on"));
        assert!(writes().into_iter().all(|count| count > 0));
        title.press(VK_F7);
        title.wait(61_000);
        let before = writes();
        title.wait(500);
        assert!(writes().into_iter().zip(before).all(|(a, b)| a > b));

        title.press(VK_F7);
        assert_all_buffs_badge(&title, "ON");
        let before = writes();
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Stopped refreshing buffs"));
        title.wait(500);
        assert_eq!(writes(), before);
        assert_all_buffs_badge(&title, "OFF");
    }

    #[test]
    fn all_buffs_retries_partial_activation_but_stays_off_if_nothing_applies() {
        use pengvin_kit::pengvin_mod::hooks::NativesApi;
        use std::cell::Cell;

        thread_local! {
            static ORIGINAL: Cell<Option<NativesApi>> = const { Cell::new(None) };
            static FAIL_MASK: Cell<u8> = const { Cell::new(0) };
        }

        unsafe extern "C" fn invoke(
            hash: u64,
            args: *const u64,
            count: usize,
            out: *mut u64,
            cap: usize,
        ) -> bool {
            let bit = match hash {
                0xB47A_FE1F_79A7_F3AB => 1,
                0x5C73_00FD_B87C_96D6 => 2,
                0x2156_8C71_16B0_B85B => 4,
                _ => 0,
            };
            if FAIL_MASK.get() & bit != 0 {
                return false;
            }
            // SAFETY: forward the original host call with its buffers unchanged.
            unsafe { (ORIGINAL.get().unwrap().invoke)(hash, args, count, out, cap) }
        }

        let title = Title::builder()
            .host(|host| {
                ORIGINAL.set(Some(host.natives));
                host.natives.invoke = invoke;
            })
            .start::<Menyoo>();
        open_all_buffs(&title);

        FAIL_MASK.set(7);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Couldn't apply buffs"));
        assert_all_buffs_badge(&title, "OFF");

        FAIL_MASK.set(4);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Some buffs unavailable; retrying"));
        assert_all_buffs_badge(&title, "ON");
        assert!(
            BUFF_NATIVES[..2]
                .iter()
                .all(|native| !title.calls(native).is_empty())
        );
        assert!(title.calls(BUFF_NATIVES[2]).is_empty());

        FAIL_MASK.set(7);
        title.wait(500);
        assert_all_buffs_badge(&title, "ON");
        FAIL_MASK.set(0);
        title.wait(500);
        assert!(!title.calls(BUFF_NATIVES[2]).is_empty());
    }

    #[test]
    fn all_buffs_do_not_reapply_after_death_or_save_loading() {
        let title = Title::start::<Menyoo>();
        open_all_buffs(&title);
        let writes = || BUFF_NATIVES.map(|native| title.calls(native).len());

        title.press(VK_RETURN);
        assert_all_buffs_badge(&title, "ON");
        let before = writes();
        title.world().player.body.health = 0;
        title.wait(500);
        title.world().player.body.health = 200;
        title.wait(500);
        assert_eq!(writes(), before);
        assert_all_buffs_badge(&title, "OFF");

        title.press(VK_RETURN);
        assert_all_buffs_badge(&title, "ON");
        let before = writes();
        title.world().loaded = false;
        title.wait(500);
        title.world().loaded = true;
        title.wait(500);
        assert_eq!(writes(), before);
        assert_all_buffs_badge(&title, "OFF");
    }

    #[test]
    fn all_buffs_suspend_without_clearing_during_fades_and_trainer_pause() {
        let title = Title::start::<Menyoo>();
        open_all_buffs(&title);
        let writes = || BUFF_NATIVES.map(|native| title.calls(native).len());

        title.press(VK_RETURN);
        let before = writes();
        title.world().faded_out = true;
        title.wait(500);
        assert_eq!(writes(), before);
        title.world().faded_out = false;
        title.wait(500);
        assert!(writes().into_iter().zip(before).all(|(a, b)| a > b));

        search_menu(&title, "pause trainer effects");
        title.press(VK_RETURN);
        let before = writes();
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Recurring trainer effects paused"));
        title.wait(500);
        assert_eq!(writes(), before);
        title.press(VK_RETURN);
        title.wait(500);
        assert!(writes().into_iter().zip(before).all(|(a, b)| a > b));
    }

    #[test]
    fn unlimited_breath_does_not_change_stamina_and_ragdoll_uses_relax_params() {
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
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN,
            VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!([drowns[0].load(Relaxed), drowns[1].load(Relaxed)], [0, 0]);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Unlimited Breath"));
        assert!(draw.texts().contains(&"ON"));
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
            VK_F7, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN,
            VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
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
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_RIGHT,
            VK_RIGHT, VK_RIGHT, VK_RIGHT, VK_RIGHT, VK_RIGHT, VK_DOWN, VK_RETURN,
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
        for vk in [
            VK_BACK, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN,
            VK_RETURN,
        ] {
            title.press(vk);
        }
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
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_RIGHT,
            VK_DOWN, VK_RETURN,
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
            VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_DOWN, VK_RETURN, VK_RETURN, VK_RETURN,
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
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_RETURN] {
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
    fn waypoint_nonzero_height_uses_ground_and_high_altitude_teleports_skip_ground() {
        let title = Title::start::<Menyoo>();
        no_world_raycast(&title);
        title.world().waypoint = Some([1520.0, -1420.0, 10.0]);
        title.world().ground = Some(20.0);
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(title.world().player.position, [1520.0, -1420.0, 20.85]);
        drop(title);

        let title = Title::start::<Menyoo>();
        title.world().ground = None;
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_RETURN,
        ] {
            title.press(vk);
        }
        let index = waypoints::PRESETS
            .iter()
            .position(|(name, _)| *name == "Ocean Beach Skydive (1200m)")
            .unwrap();
        for _ in 0..index {
            title.press(VK_DOWN);
        }
        title.press(VK_RETURN);
        assert_eq!(title.world().player.position[2], 1200.0);
    }

    #[test]
    fn waypoint_teleport_moves_the_current_vehicle() {
        let title = Title::start::<Menyoo>();
        no_world_raycast(&title);
        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        title.world().vehicle.as_mut().unwrap().body.position = [10.0, 20.0, 1.0];
        title.world().vehicle.as_mut().unwrap().body.heading = 0.5;
        title.world().waypoint = Some([120.0, 240.0, 0.0]);
        title.world().ground = Some(18.0);
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        let world = title.world();
        let vehicle = world.vehicle.as_ref().unwrap();
        assert_eq!(vehicle.position, [120.0, 240.0, 18.65]);
        assert_eq!(vehicle.velocity, [0.0, 0.0, 0.0]);
        assert_eq!(vehicle.heading, 0.5);
    }

    #[test]
    fn alt_h_heals_player_only_and_alt_b_toggles_bullet_time_with_menu_closed() {
        use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        title.answer("0x9B2B5774602469A3", |_| [0]);
        title.answer("0xC3357AF4A6E5DEC9", |_| []);
        title.answer("0x834CDF67555CB075", |_| []);
        title.answer("0x76405DE098A97F2F", |_| []);
        let scale = Arc::new(AtomicU32::new(1.0_f32.to_bits()));
        let current = Arc::clone(&scale);
        title.answer("0xAC6FA54338A21472", move |_| {
            [u64::from(current.load(Relaxed))]
        });
        let read = Arc::clone(&scale);
        title.answer("0xAF7AB7A9697D509F", move |args| {
            read.store(args[0] as u32, Relaxed);
            []
        });
        title.world().player.health = 50;
        title.world().vehicle = Some(pengvin_test::Vehicle {
            engine_health: 0.25,
            body_health: 0.5,
            tank_health: 0.75,
            ..Default::default()
        });
        assert!(title.press_with(VK_H, MOD_ALT));
        assert_eq!(title.world().player.health, 200);
        {
            let world = title.world();
            let vehicle = world.vehicle.as_ref().unwrap();
            assert_eq!(
                (
                    vehicle.engine_health,
                    vehicle.body_health,
                    vehicle.tank_health
                ),
                (0.25, 0.5, 0.75)
            );
        }
        assert!(title.press_with(VK_B, MOD_ALT));
        assert_eq!(scale.load(Relaxed), 0.35_f32.to_bits());
        assert!(title.press_with(VK_B, MOD_ALT));
        assert_eq!(scale.load(Relaxed), 1.0_f32.to_bits());
    }

    #[test]
    fn forward_teleports_along_facing_and_alt_t_works_with_the_menu_closed() {
        let title = Title::start::<Menyoo>();
        let heading = std::f32::consts::FRAC_PI_2;
        title.world().player.position = [10.0, 20.0, 3.0];
        title.world().player.heading = heading;
        title.world().player.velocity = [1.0, 2.0, 3.0];
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        {
            let world = title.world();
            let [x, y, z] = world.player.position;
            assert!((x - 5.0).abs() < 1e-4, "{x}");
            assert!((y - 20.0).abs() < 1e-4, "{y}");
            assert!((z - 3.35).abs() < 1e-4, "{z}");
            assert_eq!(world.player.velocity, [0.0, 0.0, 0.0]);
            assert!((world.player.heading - heading).abs() < 1e-6);
        }
        title.press(VK_ESCAPE);
        assert!(title.press_with(VK_T, MOD_ALT));
        let world = title.world();
        let [x, y, z] = world.player.position;
        assert!(x.abs() < 1e-4, "{x}");
        assert!((y - 20.0).abs() < 1e-4, "{y}");
        assert!((z - 3.7).abs() < 1e-4, "{z}");
    }

    #[test]
    fn forward_teleports_the_current_vehicle_by_its_heading() {
        let title = Title::start::<Menyoo>();
        let heading = std::f32::consts::FRAC_PI_2;
        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        title.world().vehicle.as_mut().unwrap().body.position = [10.0, 20.0, 1.0];
        title.world().vehicle.as_mut().unwrap().body.heading = heading;
        title.world().player.position = [99.0, 99.0, 99.0];
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        let world = title.world();
        let vehicle = world.vehicle.as_ref().unwrap();
        assert!((vehicle.position[0] - 5.0).abs() < 1e-4);
        assert!((vehicle.position[1] - 20.0).abs() < 1e-4);
        assert!((vehicle.position[2] - 1.35).abs() < 1e-4);
        assert_eq!(vehicle.velocity, [0.0, 0.0, 0.0]);
        assert!((vehicle.heading - heading).abs() < 1e-6);
        assert_eq!(world.player.position, [99.0, 99.0, 99.0]);
    }

    #[test]
    fn waypoint_uses_ground_height_not_the_waypoint_height() {
        let title = Title::start::<Menyoo>();
        no_world_raycast(&title);
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Set a waypoint first"));
        title.world().waypoint = Some([12.0, 34.0, -99.0]);
        title.world().ground = Some(19.0);
        title.press(VK_RETURN);
        assert_eq!(title.world().player.position, [12.0, 34.0, 19.85]);
    }

    fn no_world_raycast(title: &Title) {
        title.answer("0x5CE1AA79C886F927", |_| [0]);
        title.answer("0xAEF704E212175383", |_| [0]);
        title.answer("0xFE1F80AD8D9CCCDA", |_| [0]);
    }

    fn teleport_fixture(title: &Title) -> Arc<std::sync::atomic::AtomicU64> {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        no_world_raycast(title);
        let collisions = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&collisions);
        title.answer("0x9D5FCC36F5C8DF0E", move |_| {
            count.fetch_add(1, Relaxed);
            []
        });
        title.world().waypoint = Some([3000.0, 4000.0, 0.0]);
        title.world().ground = None;
        collisions
    }

    #[test]
    fn teleport_waits_for_streamed_collision_instead_of_using_stale_ground() {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

        let title = Title::start::<Menyoo>();
        let hit_ready = Arc::new(AtomicBool::new(false));
        title.world().waypoint = Some([12.0, 34.0, -99.0]);
        // The stale heightmap value sits below the destination; it must not be used while
        // the shape-test has not hit streamed ground.
        title.world().ground = Some(-20.0);
        title.answer("0x5CE1AA79C886F927", |_| [1]);
        title.answer("0x9D5FCC36F5C8DF0E", |_| []);
        let ready = Arc::clone(&hit_ready);
        title.answer("0xAEF704E212175383", move |args| {
            let hit = ready.load(Relaxed);
            // SAFETY: the mod passes writable, 16-byte aligned output cells.
            unsafe {
                (args[1] as *mut u32).write(hit.into());
                let coords = args[2] as *mut f32;
                coords.write(0.0);
                coords.add(1).write(0.0);
                coords.add(2).write(20.0);
            }
            [2]
        });
        title.answer("0xFE1F80AD8D9CCCDA", |_| [1]);
        let from = title.world().player.position;
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert_eq!(title.world().player.position, from);
        hit_ready.store(true, Relaxed);
        title.frame();
        assert_eq!(title.world().player.position, [12.0, 34.0, 20.85]);
    }

    #[test]
    fn distant_teleport_preserves_origin_until_collision_is_ready() {
        use std::sync::atomic::Ordering::Relaxed;
        let title = Title::start::<Menyoo>();
        let collisions = teleport_fixture(&title);
        let from = title.world().player.position;
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(collisions.load(Relaxed) > 0);
        assert_eq!(title.world().player.position, from);
        title.world().ground = Some(17.0);
        title.wait(120);
        assert_eq!(title.world().player.position, [3000.0, 4000.0, 17.85]);
    }

    #[test]
    fn failed_distant_teleport_keeps_origin_after_short_timeout() {
        use std::sync::atomic::Ordering::Relaxed;
        let title = Title::start::<Menyoo>();
        let collisions = teleport_fixture(&title);
        let from = title.world().player.position;
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        title.wait(4100);
        assert!(collisions.load(Relaxed) >= 2);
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
        let collisions = teleport_fixture(&title);
        let from = title.world().player.position;
        for vk in [VK_F7, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        for vk in [VK_BACK, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(collisions.load(Relaxed) > 0);
        title.wait(4100);
        assert_eq!(title.world().player.position, from);
        title.wait(400);
        assert_eq!(title.world().clock, [23, 15, 0]);
    }

    #[test]
    fn stopping_or_replacing_a_macro_cancels_its_pending_teleport() {
        use std::sync::atomic::Ordering::Relaxed;
        for replace in [false, true] {
            let title = Title::start::<MenyooWithMacro>();
            let collisions = teleport_fixture(&title);
            let from = title.world().player.position;
            for vk in [VK_F7, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_RETURN] {
                title.press(vk);
            }
            assert!(collisions.load(Relaxed) > 0);
            if replace {
                title.press(VK_DOWN);
            }
            title.world().ground = Some(17.0);
            title.press(VK_RETURN);
            title.wait(400);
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
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Vehicle repaired and cleaned")
        );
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
        for vk in [
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert!(!title.world().player.visible);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert!(title.world().player.visible);
        assert!(!title.draw().texts().contains(&"ON"));
    }

    #[test]
    fn observed_badges_refresh_only_on_relevant_pages() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        const CLOCK: &str = "0xE140157F368C1995";
        const PLAYER_PED: &str = "PLAYER::PLAYER_PED_ID";
        let title = Title::start::<Menyoo>();
        let paused = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&paused);
        title.answer(CLOCK, move |_| [read.load(Relaxed)]);
        let write = Arc::clone(&paused);
        title.answer("0x6D40C881B2E5A6F3", move |args| {
            write.store(args[0], Relaxed);
            []
        });
        for vk in [VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"World"));
        assert!(title.calls(CLOCK).is_empty());
        for vk in [VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Weather"));
        assert!(title.calls(CLOCK).is_empty());
        for vk in [VK_UP, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Weather Presets"));
        assert!(title.calls(CLOCK).is_empty());
        for vk in [VK_BACK, VK_BACK, VK_BACK, VK_UP, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Time"));
        assert!(title.draw().texts().contains(&"OFF"));
        assert_eq!(title.calls(CLOCK).len(), 1);
        assert!(title.calls(PLAYER_PED).is_empty());

        title.press(VK_UP);
        let before_action = title.calls(CLOCK).len();
        title.press(VK_RETURN);
        assert_eq!(title.calls(CLOCK).len(), before_action + 2);
        assert_eq!(paused.load(Relaxed), 1);
        assert!(title.draw().texts().contains(&"ON"));

        paused.store(0, Relaxed);
        title.frame();
        assert!(title.draw().texts().contains(&"OFF"));
        let before_unavailable = title.calls(CLOCK).len();
        title.world().loaded = false;
        title.frame();
        assert_eq!(title.calls(CLOCK).len(), before_unavailable);
        assert!(title.draw().texts().contains(&"?"));
        paused.store(1, Relaxed);
        title.world().loaded = true;
        title.frame();
        assert_eq!(title.calls(CLOCK).len(), before_unavailable + 1);
        assert!(title.draw().texts().contains(&"ON"));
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
        for vk in [VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_RETURN, VK_UP] {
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
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_RETURN,
        ] {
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
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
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
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(can_burst.load(Relaxed), 0);
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_RETURN);
        assert_eq!(can_burst.load(Relaxed), 1);
        assert!(title.draw().texts().contains(&"OFF"));

        let door_reads = title.calls("0xB0DB962C379802EB").len();
        let tire_reads = title.calls("0x04A118052839F2CC").len();
        title.world().vehicle = None;
        title.frame();
        assert!(title.draw().texts().contains(&"?"));
        title.press(VK_PRIOR);
        assert!(title.draw().texts().contains(&"Toggle Door Locks"));
        assert!(title.draw().texts().contains(&"?"));
        assert_eq!(title.calls("0xB0DB962C379802EB").len(), door_reads);
        assert_eq!(title.calls("0x04A118052839F2CC").len(), tire_reads);

        let replacement = [pengvin_test::VEHICLE[0] + 1, pengvin_test::VEHICLE[1]];
        title.answer("0xE5D157829F6B52FE", move |_| replacement);
        title.answer("0xB0DB962C379802EB", move |args| {
            assert_eq!(args, replacement);
            [2]
        });
        title.answer("0x04A118052839F2CC", move |args| {
            assert_eq!(args, replacement);
            [0]
        });
        title.frame();
        assert_eq!(
            title.calls("0xB0DB962C379802EB")[door_reads..],
            [replacement]
        );
        assert_eq!(
            title.calls("0x04A118052839F2CC")[tire_reads..],
            [replacement]
        );
        assert!(title.draw().texts().contains(&"ON"));
        title.press(VK_NEXT);
        title.press(VK_UP);
        assert!(title.draw().texts().contains(&"Toggle Bulletproof Tires"));
        assert!(title.draw().texts().contains(&"ON"));
    }

    #[test]
    fn weather_catalog_can_select_a_preset_outside_the_shortcuts() {
        let title = Title::start::<Menyoo>();
        title.answer("0xE140157F368C1995", |_| [0]);
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_RETURN, VK_UP, VK_RETURN, VK_UP,
            VK_RETURN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert!(title.world().weather_is("sandstorm"));
        assert!(title.world().weather_is_kept);
        title.press(VK_BACK);
        title.press(VK_BACK);
        title.press(VK_UP);
        title.press(VK_RETURN);
        assert!(!title.world().weather_is_kept);
    }

    #[test]
    fn world_controls_set_time_then_release_owned_weather() {
        let title = Title::start::<Menyoo>();
        title.answer("0xE140157F368C1995", |_| [0]);
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(title.world().clock, [6, 0, 0]);
        assert!(!title.world().weather_is_kept);
        for vk in [
            VK_BACK, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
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
        for vk in [
            VK_F7, VK_DOWN, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_DOWN, VK_RETURN,
        ] {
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
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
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
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_UP, VK_RETURN,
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
        title.answer("0x95BE623A0D24F67E", |_| [0, 0]);
        title.answer("0xA44F6468DBED263F", |_| [0, 0]);
        for flag in [
            "0xB68DFF497791C813",
            "0x0E3B205C046D5EFD",
            "0xFF5F4068312543A6",
            "0xA7E3A4AAB81B1688",
            "0xB74019DCAC1734B0",
            "0x0A8CF4A1EE838F2E",
            "0x901064EEAAD847DB",
            "0x0D0FF113D58B1E2A",
            "0xD3F03E97A81BA832",
            "0xE890D75D3AD79003",
            "0xD464F8E521B3E7B4",
        ] {
            title.answer(flag, |_| [0]);
        }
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
            u64::from(1.15_f32.to_bits()),
            "Fast Run should apply the title's maximum move-rate override"
        );
        assert!(title.draw().texts().contains(&"ON"));
        title.world().player.swimming = true;
        title.frame();
        assert_eq!(cleared.load(Relaxed), 1);
        title.world().player.swimming = false;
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
    fn fast_run_pushes_relative_force() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        let title = Title::start::<Menyoo>();
        title.answer("0x5AF5C62EF7A407F0", |_| []);
        title.answer("0xA61F8F084BE6748A", |_| []);
        title.answer("0xBC408BA01CA9B0AA", |_| [0]);
        let packed = |x: f32, y: f32| u64::from(x.to_bits()) | (u64::from(y.to_bits()) << 32);
        title.answer("0x95BE623A0D24F67E", move |_| [packed(7.0, 0.0), 0]);
        title.answer("0xA44F6468DBED263F", move |_| [packed(1.0, 0.0), 0]);
        for flag in [
            "0xB68DFF497791C813",
            "0x0E3B205C046D5EFD",
            "0xFF5F4068312543A6",
            "0xA7E3A4AAB81B1688",
            "0xB74019DCAC1734B0",
            "0x0A8CF4A1EE838F2E",
            "0x901064EEAAD847DB",
            "0x0D0FF113D58B1E2A",
            "0xE890D75D3AD79003",
            "0xD464F8E521B3E7B4",
        ] {
            title.answer(flag, |_| [0]);
        }
        title.answer("0xD3F03E97A81BA832", |_| [1]);
        let forces = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&forces);
        title.answer("0xCCC0F63B0EA170A2", move |args| {
            assert_eq!(args[2], 1);
            assert_eq!(args[4], 0);
            count.fetch_add(1, Relaxed);
            []
        });
        open_movement(&title);
        title.press(VK_RETURN);
        title.wait(400);
        assert!(forces.load(Relaxed) > 0);
    }

    #[test]
    fn fast_swim_follows_camera_with_keyboard_and_pad_in_surface_and_dive_states() {
        use pengvin_kit::pengvin_mod::input::VK_LSHIFT;
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_6};
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

        let title = Title::start::<Menyoo>();
        title.answer("0xBC408BA01CA9B0AA", |_| [0]);
        let diving = Arc::new(AtomicBool::new(false));
        let underwater = Arc::clone(&diving);
        title.answer("0xAC66D0CB3FDB7965", move |_| {
            [underwater.load(Relaxed).into()]
        });
        title.answer("0xA7D6A859FDAD2D4A", |_| {
            [
                u64::from((-FRAC_PI_6).to_bits()),
                u64::from(FRAC_PI_2.to_bits()),
            ]
        });
        open_movement(&title);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        title.press(VK_ESCAPE);
        title.world().player.position = [10.0, 20.0, 40.0];
        title.world().player.swimming = true;

        let velocity = "0x91692E90E3664484";
        title.key(VK_W, true);
        title.frame();
        assert!(title.calls(velocity).is_empty());
        title.key(VK_LSHIFT, true);
        title.frame();
        let calls = title.calls(velocity);
        let args = calls.last().unwrap();
        assert_eq!(args[..2], pengvin_test::PLAYER);
        assert!((f32::from_bits(args[2] as u32) + 13.5 * FRAC_PI_6.cos()).abs() < 0.01);
        assert!(f32::from_bits((args[2] >> 32) as u32).abs() < 0.01);
        assert!((f32::from_bits(args[3] as u32) + 3.5).abs() < 0.01);
        assert!(title.calls("0x5AF5C62EF7A407F0").is_empty());

        title.key(VK_W, false);
        title.key(VK_LSHIFT, false);
        assert_eq!(title.calls(velocity).len(), calls.len());
        title.world().player.swimming = false;
        title.pad(Some(Pad {
            buttons: PAD_A,
            left_y: 0.8,
            ..Pad::default()
        }));
        title.frame();
        assert_eq!(title.calls(velocity).len(), calls.len());
        diving.store(true, Relaxed);
        title.frame();
        assert!(title.calls(velocity).len() > calls.len());
        let boosted = title.calls(velocity).len();
        title.world().vehicle = Some(pengvin_test::Vehicle::default());
        title.frame();
        assert_eq!(title.calls(velocity).len(), boosted);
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
        let reads = title.calls("0xBC408BA01CA9B0AA").len();
        level.store(0, Relaxed);
        title.wait(400);
        assert_eq!(level.load(Relaxed), 2);
        assert_eq!(title.calls("0xBC408BA01CA9B0AA").len(), reads);
    }

    #[test]
    fn scenario_task_and_prompt_reset_use_the_verified_native_layout() {
        use std::sync::Mutex;
        let title = Title::start::<Menyoo>();
        title.world().player.position = [10.0, 20.0, 30.0];
        let scenario = Arc::new(Mutex::new(Vec::<u64>::new()));
        let seen = Arc::clone(&scenario);
        title.answer("0x9991D4F1CDD40215", move |args| {
            *seen.lock().unwrap() = args.to_vec();
            []
        });
        title.answer("0x834CDF67555CB075", |_| []);
        title.answer("0x40BE3B9CE6EC01B3", |_| []);
        let ok = title.run(|| {
            let host = title.host();
            let player = host.game().player().unwrap();
            native_actions::use_scenario(host.natives(), player)
        });
        assert!(ok);
        let args = scenario.lock().unwrap();
        assert_eq!(args.len(), 10);
        assert_eq!(args[0], pengvin_test::PLAYER[0]);
        assert_eq!(args[1], pengvin_test::PLAYER[1]);
        assert_eq!(
            args[2],
            u64::from(10.0_f32.to_bits()) | (u64::from(20.0_f32.to_bits()) << 32)
        );
        assert_eq!(args[3], u64::from(30.0_f32.to_bits()));
        assert_eq!(args[4], u64::from(35.0_f32.to_bits()));
        assert_eq!(&args[5..], &[u64::from(u32::MAX), 1, 0, 0, 0]);
        drop(args);
        let ok = title.run(|| {
            let host = title.host();
            let player = host.game().player().unwrap();
            native_actions::fix_world_prompts(host.natives(), player)
        });
        assert!(ok);
        let flags = title.calls("0x40BE3B9CE6EC01B3");
        assert_eq!(&flags[0][2..], &[380, 0]);
        assert_eq!(&flags[1][2..], &[113, 0]);
        assert_eq!(title.calls("0x834CDF67555CB075").len(), 1);
    }

    #[test]
    fn favorites_pin_open_execute_and_unpin() {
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
        title.press(VK_F7);
        title.press(VK_RETURN);
        assert!(
            title
                .draw()
                .texts()
                .iter()
                .any(|text| text.contains("No favorites yet"))
        );
        title.press(VK_BACK);
        title.press(VK_DOWN);
        title.press(VK_RETURN);
        title.press(VK_TAB);
        assert!(title.draw().texts().contains(&"Pinned Heal & Refill"));
        let path = title.data_dir().join(FAVORITES_FILE);
        let saved = load_favorites(&path).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].label, "Heal & Refill");
        title.press(VK_BACK);
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Favourites"));
        assert!(draw.texts().contains(&"Heal & Refill"));
        title.world().player.health = 50;
        title.press(VK_RETURN);
        assert_eq!(title.world().player.health, 200);
        title.press(VK_TAB);
        assert!(title.take_toasts().is_empty());
        assert!(
            title
                .draw()
                .texts()
                .iter()
                .any(|line| line.contains("No favorites yet"))
        );
        assert!(load_favorites(&path).unwrap().is_empty());
    }

    fn initial_pins() -> impl Iterator<Item = (&'static str, &'static str)> {
        [
            Page::Main,
            Page::Player,
            Page::Health,
            Page::Movement,
            Page::BodyStats,
            Page::Cash,
            Page::Relationship,
            Page::CriminalProfile,
            Page::Vehicle,
            Page::Teleport,
            Page::WorldTime,
            Page::WorldWeather,
            Page::Weapons,
        ]
        .into_iter()
        .flat_map(|page| {
            page.rows().iter().filter_map(move |&(label, item)| {
                (pinnable_item(item)
                    && !(page == Page::Player
                        && matches!(label, "Heal & Refill" | "Clear Wanted Level")))
                .then_some((page.title(), label))
            })
        })
        .take(63)
    }

    fn oversized_pins() -> String {
        "Unknown Page\tUnknown row\n".repeat(1_400)
    }

    struct MenyooWithPins<const OVERSIZED: bool>(Menyoo);

    impl<const OVERSIZED: bool> NativeMod for MenyooWithPins<OVERSIZED> {
        const HAS_OVERLAY: bool = true;
        const HAS_KEY_LISTENER: bool = true;

        fn init(host: Host) -> Result<Self, String> {
            let path = Path::new(host.data_dir()).join(FAVORITES_FILE);
            let mut file = File::create(path).unwrap();
            if OVERSIZED {
                file.write_all(oversized_pins().as_bytes()).unwrap();
            } else {
                for (page, row) in initial_pins() {
                    writeln!(file, "{page}\t{row}").unwrap();
                }
            }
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
    fn favorites_enforce_the_same_limits_on_disk_and_live() {
        let read_rows = |path: &Path| {
            load_favorites(path)
                .unwrap()
                .into_iter()
                .map(|favorite| (favorite.page.title(), favorite.label))
                .collect::<Vec<_>>()
        };
        let title = Title::start::<MenyooWithPins<false>>();
        let path = title.data_dir().join(FAVORITES_FILE);
        let mut expected: Vec<_> = initial_pins().collect();
        assert_eq!(expected.len(), 63);
        assert_eq!(read_rows(&path), expected);
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_TAB] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Pinned Heal & Refill"));
        expected.push(("Player", "Heal & Refill"));
        for vk in [VK_DOWN, VK_TAB] {
            title.press(vk);
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Favorites limit reached (64)")
        );
        assert_eq!(read_rows(&path), expected);

        let over_cap = title.data_dir().join("OverCap.tsv");
        let mut disk = fs::read_to_string(&path).unwrap();
        disk.push_str("Player\tClear Wanted Level\n");
        fs::write(&over_cap, disk).unwrap();
        assert_eq!(read_rows(&over_cap), expected);

        for vk in [VK_BACK, VK_RETURN, VK_UP, VK_TAB] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"63 / 63"));
        assert!(title.draw().texts().contains(&"Unpinned Heal & Refill"));
        expected.pop();
        assert_eq!(read_rows(&path), expected);
        for vk in [VK_BACK, VK_DOWN, VK_RETURN, VK_DOWN, VK_TAB] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Pinned Clear Wanted Level"));
        expected.push(("Player", "Clear Wanted Level"));
        assert_eq!(read_rows(&path), expected);

        let temporary = title.data_dir().join("MenuFavourites.tsv.tmp");
        fs::write(&temporary, "abandoned write").unwrap();
        for vk in [VK_BACK, VK_RETURN, VK_UP, VK_TAB] {
            title.press(vk);
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Unpinned Clear Wanted Level")
        );
        expected.pop();
        assert_eq!(read_rows(&path), expected);
        assert_eq!(fs::read_to_string(&temporary).unwrap(), "abandoned write");

        let rename_conflict = title.data_dir().join("RenameConflict.tsv");
        fs::create_dir(&rename_conflict).unwrap();
        assert!(save_favorites(&rename_conflict, std::iter::empty()).is_err());
        assert!(rename_conflict.is_dir());
        let temps: Vec<_> = fs::read_dir(title.data_dir())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "tmp"))
            .collect();
        assert_eq!(temps, [temporary]);

        let short = title.data_dir().join("Short.tsv");
        fs::write(
            &short,
            "# Pins\nPlayer\tHeal & Refill\nPlayer\tHeal & Refill\nUnknown\tHeal & Refill\n\
             Player\tUnknown row\nTime\tClock Hour\nAircraft & Boats\tHelicopters\n\
             Player\tClear Wanted Level\n",
        )
        .unwrap();
        assert_eq!(
            read_rows(&short),
            [
                ("Player", "Heal & Refill"),
                ("Player", "Clear Wanted Level")
            ]
        );
        drop(title);

        let title = Title::start::<MenyooWithPins<true>>();
        let path = title.data_dir().join(FAVORITES_FILE);
        assert_eq!(
            load_favorites(&path).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_TAB] {
            title.press(vk);
        }
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Favorites not saved: MenuFavourites.tsv could not be loaded")
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), oversized_pins());
    }

    #[test]
    fn clock_selectors_apply_and_closed_menu_stops_polling() {
        let title = Title::start::<Menyoo>();
        title.answer("0xE140157F368C1995", |_| [0]);
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_UP, VK_RETURN, VK_RETURN, VK_RIGHT, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert_eq!(title.world().clock, [13, 0, 0]);
        let reads = title.calls("PLAYER::PLAYER_PED_ID").len();
        title.press(VK_ESCAPE);
        title.frame();
        assert_eq!(title.calls("PLAYER::PLAYER_PED_ID").len(), reads);
    }

    #[test]
    fn selectors_cycle_values_and_wrap() {
        let mut menu = Menu::default();
        assert_eq!(menu.selector_value(Selector::KarmaTarget), "Both");
        menu.adjust_selector(Selector::KarmaTarget, 1);
        assert_eq!(menu.selector_value(Selector::KarmaTarget), "Jason");
        menu.adjust_selector(Selector::KarmaTarget, -1);
        assert_eq!(menu.selector_value(Selector::KarmaTarget), "Both");
        menu.adjust_selector(Selector::KarmaTier, 1);
        assert_eq!(menu.selector_value(Selector::KarmaTier), "Hardened");
        menu.adjust_selector(Selector::RelationshipPoints, -1);
        assert_eq!(menu.selector_value(Selector::RelationshipPoints), "45");
        menu.adjust_selector(Selector::WantedLevel, -1);
        assert_eq!(menu.selector_value(Selector::WantedLevel), "6 stars");
        for _ in 0..5 {
            menu.adjust_selector(Selector::KarmaTier, 1);
        }
        assert_eq!(menu.selector_value(Selector::KarmaTier), "Hardened");
        menu.adjust_selector(Selector::KarmaScore, 1);
        assert_eq!(menu.selector_value(Selector::KarmaScore), "+5");
        menu.adjust_selector(Selector::KarmaScore, 1);
        assert_eq!(menu.selector_value(Selector::KarmaScore), "+10");
        menu.adjust_selector(Selector::ClockMinute, -1);
        assert_eq!(menu.selector_value(Selector::ClockMinute), "55");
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
            let mut profiles = title
                .run(|| {
                    let host = title.host();
                    karma::set_tier_target(host.natives(), karma::Target::Jason, tier)
                })
                .unwrap();
            profiles.remove(0)
        };
        assert_eq!(set(0).score, 10.0);
        assert_eq!(state.lock().unwrap().1, 0);
        assert_eq!(set(1).score, -26.0);
        assert_eq!(set(4).condition, 3);
        let mut cleared = title
            .run(|| {
                let host = title.host();
                karma::clear_target(host.natives(), karma::Target::Jason)
            })
            .unwrap();
        let cleared = cleared.remove(0);
        assert_eq!((cleared.score, cleared.condition), (10.0, 0));
        *state.lock().unwrap() = (-56.0, 0);
        title.run(|| {
            let host = title.host();
            let profile = karma::read_target(host.natives(), karma::Target::Jason).unwrap()[0];
            let lock = karma::lock(profile);
            *state.lock().unwrap() = (0.0, 0);
            karma::restore(host.natives(), lock).unwrap();
        });
        assert_eq!(*state.lock().unwrap(), (-56.0, 0));
    }

    #[test]
    fn karma_target_both_updates_both_protagonists() {
        use std::collections::HashMap;
        use std::sync::Mutex;
        let title = Title::start::<Menyoo>();
        let state = Arc::new(Mutex::new(HashMap::<u32, (f32, i32)>::new()));
        let read = Arc::clone(&state);
        title.answer("0xDBC5FD94E329B1B7", move |args| {
            let key = args[0] as u32;
            let (score, _) = *read.lock().unwrap().get(&key).unwrap_or(&(0.0, 0));
            [u64::from(score.to_bits())]
        });
        let read = Arc::clone(&state);
        title.answer("0x8E7E5529D775CC9F", move |args| {
            let key = args[0] as u32;
            [read.lock().unwrap().get(&key).map_or(0, |(_, c)| *c) as u64]
        });
        title.answer("0x6FD083FFCF8D1155", |_| [7]);
        let write = Arc::clone(&state);
        title.answer("0x4FA3A918D3A62600", move |args| {
            let mut state = write.lock().unwrap();
            let entry = state.entry(args[0] as u32).or_insert((0.0, 0));
            entry.0 = f32::from_bits(args[1] as u32);
            []
        });
        let write = Arc::clone(&state);
        title.answer("0xB99BA0E3611EFFBB", move |args| {
            let mut state = write.lock().unwrap();
            let entry = state.entry(args[0] as u32).or_insert((0.0, 0));
            entry.1 = args[1] as i32;
            []
        });
        let profiles = title.run(|| {
            let host = title.host();
            karma::set_tier_target(host.natives(), karma::Target::Both, 1).unwrap()
        });
        assert_eq!(profiles.len(), 2);
        assert_eq!(
            title.run(|| {
                let host = title.host();
                karma::clear_target(host.natives(), karma::Target::Both)
                    .unwrap()
                    .len()
            }),
            2
        );
        let state = state.lock().unwrap();
        for key in [0x257E_5BAC_u32, 0x2FE5_AF54] {
            let entry = state.get(&key).copied().unwrap();
            assert_eq!(entry.1, 0);
            if profiles.iter().any(|p| p.key == key) {
                assert_eq!(entry.0, 10.0);
            }
        }
    }

    #[test]
    fn cash_page_reads_live_pocket_and_buckme_balances() {
        let title = Title::start::<Menyoo>();
        title.answer("0x5C09919CEC2DCB5D", |_| [0xC000_0002]);
        title.answer("0xF130826A5222E183", |args| {
            assert_eq!(args[0], 0xC000_0002);
            assert_eq!(args[1], 0x7C40_7083);
            let amount = match args[2] {
                0x96F2_DE61 => 1250,
                0x545A_A73A => 450000,
                pathset => panic!("unexpected pathset {pathset:#x}"),
            };
            [amount]
        });
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_RETURN, VK_RETURN] {
            title.press(vk);
        }
        assert!(title.take_toasts().is_empty());
        let draw = title.draw();
        assert!(draw.outside().is_empty());
        let texts = draw.texts().join(" ");
        assert!(texts.contains("Refresh: Pocket $1250 | BuckMe $450000"));
        assert!(texts.contains("Pocket $1250 | BuckMe $450000"));
        assert!(texts.contains("Balances refreshed"));
        assert!(texts.contains("Amount (Pocket & BuckMe)"));
        assert!(texts.contains("Pocket Cash: Add +$1,000"));
        assert!(texts.contains("Pocket Cash: Remove -$1,000"));
        assert!(texts.contains("BuckMe: Add +$1,000"));
        assert!(texts.contains("BuckMe: Remove -$1,000"));
        assert!(texts.contains("BuckMe: Set to $0"));

        let reads = || title.calls("0xF130826A5222E183").len();
        let initial = reads();
        title.wait(100);
        assert_eq!(reads(), initial);
        title.wait(200);
        assert_eq!(reads(), initial + 2);
        title.press(VK_RETURN);
        assert!(reads() > initial + 2);

        title.world().loaded = false;
        title.frame();
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Refresh: show current balances")
        );
        title.world().loaded = true;
        let before = reads();
        title.frame();
        assert_eq!(reads(), before + 2);
    }

    #[test]
    fn invalid_relationship_points_and_nonfinite_native_rates_are_rejected() {
        let title = Title::start::<Menyoo>();
        let host = title.host();
        title.answer("0x5AF5C62EF7A407F0", |_| []);
        title.answer("0xAF7AB7A9697D509F", |_| []);
        title.run(|| {
            let natives = host.natives();
            let player = host.game().player().unwrap();
            for points in [-1, 101] {
                assert_eq!(
                    relationship::set(host, natives, points),
                    Err("Relationship points must be between 0 and 100"),
                );
            }
            for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                assert!(!native_actions::set_move_rate(natives, player, value));
                assert!(!native_actions::set_time_scale(natives, value));
            }
            assert!(native_actions::set_move_rate(natives, player, 1.25));
            assert!(native_actions::set_time_scale(natives, 0.5));
        });
        let [a, b] = pengvin_test::PLAYER;
        assert_eq!(
            title.calls("0x5AF5C62EF7A407F0"),
            [vec![a, b, 1.25f32.to_bits().into()]]
        );
        assert_eq!(
            title.calls("0xAF7AB7A9697D509F"),
            [vec![u64::from(0.5f32.to_bits())]]
        );
    }

    #[test]
    fn cash_amount_selector_formats_currency_and_cycles() {
        let mut menu = Menu::default();
        assert_eq!(menu.selector_value(Selector::CashAmount), "$1,000");
        menu.adjust_selector(Selector::CashAmount, -1);
        assert_eq!(menu.selector_value(Selector::CashAmount), "$500");
        menu.adjust_selector(Selector::CashAmount, -1);
        assert_eq!(menu.selector_value(Selector::CashAmount), "$100");
        menu.adjust_selector(Selector::CashAmount, -1);
        assert_eq!(menu.selector_value(Selector::CashAmount), "$25,000");
        assert_eq!(menu.selected_cash_amount(), 25_000);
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
        for vk in [
            VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_RETURN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert!(title.take_toasts().is_empty());
        let draw = title.draw_at(1568, 882);
        assert!(draw.outside().is_empty());
        let popup = draw
            .shapes
            .iter()
            .find(|shape| shape.color == [0.075, 0.09, 0.13, 0.97])
            .expect("notice popup");
        let popup_right = popup.area[0] + popup.area[2];
        for text in draw.shapes.iter().filter(|shape| {
            !shape.text.is_empty()
                && shape.area[1] >= popup.area[1] - 1.0
                && shape.area[1] <= popup.area[1] + popup.area[3]
        }) {
            assert!(
                text.area[0] + text.area[2] <= popup_right + 0.5,
                "notice text spilled: {}",
                text.text
            );
        }
        let texts = draw.texts().join(" ");
        assert!(texts.contains("Health 25") && texts.contains("Muscle 25"));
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
        for vk in [VK_F7, VK_DOWN, VK_RETURN, VK_UP, VK_UP, VK_RETURN] {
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

    fn select_plate_prompt(title: &Title) {
        for vk in [VK_F7, VK_DOWN, VK_DOWN, VK_RETURN] {
            title.press(vk);
        }
        for _ in 0..9 {
            title.press(VK_DOWN);
        }
    }

    #[test]
    fn license_plate_prompt_ignores_punctuation_and_repeated_enter() {
        let title = Title::start::<Menyoo>();
        select_plate_prompt(&title);
        title.hold(VK_RETURN, 500);
        title.type_text("ab-_123456!");
        assert!(
            title
                .draw()
                .texts()
                .contains(&"License plate (6 characters): AB1234_")
        );
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Get in a vehicle first"));
        title.press(VK_RETURN);
        title.type_text(" ! ");
        title.press(VK_RETURN);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Enter a 6-character license plate")
        );
    }

    #[test]
    fn license_plate_prompt_orders_pending_text_before_editing_and_submission() {
        use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

        static PENDING: AtomicU32 = AtomicU32::new(0);
        unsafe extern "C" fn drain(_: usize, out: *mut u32, cap: usize) -> usize {
            let ch = PENDING.swap(0, Relaxed);
            if ch == 0 || cap == 0 {
                return 0;
            }
            // SAFETY: the host callback supplies at least one writable slot.
            unsafe { out.write(ch) };
            1
        }

        let title = Title::builder()
            .host(|host| host.input_ext.drain_typed = drain)
            .start::<Menyoo>();
        select_plate_prompt(&title);
        title.press(VK_RETURN);
        PENDING.store(u32::from('a'), Relaxed);
        title.press(VK_BACK);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"License plate (6 characters): _")
        );

        PENDING.store(u32::from('b'), Relaxed);
        title.press(VK_RETURN);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Enter a 6-character license plate")
        );
    }

    #[test]
    fn license_plate_prompt_keeps_controller_navigation_out_of_vehicle_menu() {
        let title = Title::start::<Menyoo>();
        select_plate_prompt(&title);
        title.press_pad(PAD_A);
        title.type_text("abc");
        title.press_pad(PAD_DPAD_UP);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"License plate (6 characters): ABC_")
        );
        title.press_pad(PAD_A);
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Enter a 6-character license plate")
        );
        title.press_pad(PAD_A);
        title.press_pad(PAD_B);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Set License Plate..."));
        assert!(!draw.texts().contains(&"License plate (6 characters): _"));
    }

    #[test]
    fn apex_parts_no_vehicle_warning_yields_to_hotkey_feedback_until_rescan() {
        let title = Title::start::<Menyoo>();
        title.press(VK_F7);
        assert!(title.press_with(VK_F, MOD_CTRL));
        title.type_text("apex parts");
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Search Results"));
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Vehicle"));
        assert!(draw.texts().contains(&"Apex Parts"));

        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Rescan"));
        assert!(draw.texts().contains(&"Get in a vehicle first"));
        title.world().waypoint = None;
        title.press(VK_F6);
        title.wait(500);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Set a waypoint first"));
        assert!(!draw.texts().contains(&"Get in a vehicle first"));
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Get in a vehicle first"));

        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Vehicle"));
        assert!(draw.texts().contains(&"Apex Parts"));
        assert!(!draw.texts().contains(&"Rescan"));
    }

    #[test]
    fn menu_search_matches_terms_and_jumps_without_running_the_action() {
        let title = Title::start::<Menyoo>();
        title.world().player.wanted_level = 3;
        assert!(!title.press_with(VK_F, MOD_CTRL));
        title.press(VK_F7);
        assert!(title.press_with(VK_F, MOD_CTRL));
        title.type_text("  wAnTeD   Player clear  ");
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Search Results"));
        assert!(draw.texts().contains(&"Clear Wanted Level"));
        assert!(draw.texts().contains(&"Player"));
        assert!(!draw.texts().contains(&"Toggle Never Wanted"));

        title.press(VK_RETURN);
        assert!(!title.draw().texts().contains(&"Search Results"));
        assert_eq!(title.world().player.wanted_level, 3);
        title.press(VK_RETURN);
        assert_eq!(title.world().player.wanted_level, 0);
    }

    #[test]
    fn menu_search_empty_results_and_cancel_preserve_the_source_selection() {
        let title = Title::start::<Menyoo>();
        title.press(VK_F7);
        for _ in 0..4 {
            title.press_pad(PAD_DPAD_DOWN);
        }
        title.press_pad(PAD_A);
        title.type_text("   ");
        title.press_pad(PAD_A);
        assert!(title.draw().texts().contains(&"Main Menu"));

        title.press_pad(PAD_A);
        title.type_text("zzz nil");
        title.press_pad(PAD_A);
        assert!(title.draw().texts().contains(&"No matching menu options"));
        title.press_pad(PAD_A);
        assert!(title.draw().texts().contains(&"No matching menu options"));

        assert!(title.press_with(VK_F, MOD_CTRL));
        title.type_text("repair");
        title.press_pad(PAD_B);
        assert!(title.draw().texts().contains(&"No matching menu options"));

        assert!(title.press_with(VK_F, MOD_CTRL));
        title.type_text("repair");
        title.press_pad(PAD_A);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Repair + Clean Vehicle"));
        assert!(!draw.texts().contains(&"No matching menu options"));
        title.press_pad(PAD_B);
        title.press_pad(PAD_A);
        assert!(title.draw().texts().contains(&"Search menu options: _"));
    }

    fn search_menu(title: &Title, query: &str) {
        assert!(title.press_with(VK_F, MOD_CTRL));
        title.type_text(query);
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Search Results"));
    }

    #[test]
    fn menu_search_jumps_to_fixed_commands_on_list_pages() {
        let title = Title::start::<MenyooWithMacro>();
        title.press(VK_F7);

        search_menu(&title, "save current loadout");
        assert!(title.draw().texts().contains(&"Save Current Loadout..."));
        title.press(VK_RETURN);
        title.press(VK_RETURN);
        assert!(
            title.draw().texts().contains(
                &"Loadout name (letters, digits, spaces, - and _): _"
            )
        );
        title.press(VK_ESCAPE);

        search_menu(&title, "save this location");
        assert!(title.draw().texts().contains(&"Save This Location"));
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Old Pier"));
        title.world().player.position = [10.0, 20.0, 30.0];
        title.press(VK_RETURN);
        let saved = locations::load(&title.data_dir().join("Favourites.ini")).unwrap();
        assert!(saved.iter().any(|location| location.pos == Vec3::new(10.0, 20.0, 30.0)));

        search_menu(&title, "stop running script");
        assert!(title.draw().texts().contains(&"Stop Running Script"));
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Evening"));
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"No script running"));
    }

    #[test]
    fn menu_search_back_preserves_the_selected_landmark() {
        let title = Title::start::<Menyoo>();
        title.press(VK_F7);
        search_menu(&title, "teleport to landmark");
        title.press(VK_RETURN);
        title.press(VK_RETURN);
        title.press(VK_NEXT);
        let selected = format!("{} / {}", ROWS + 1, waypoints::PRESETS.len());
        assert!(title.draw().texts().contains(&selected.as_str()));

        search_menu(&title, "repair");
        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&waypoints::PRESETS[ROWS].0));
        assert!(draw.texts().contains(&selected.as_str()));
    }

    #[test]
    fn menu_search_back_clamps_selection_when_loadouts_disappear() {
        let title = Title::start::<Menyoo>();
        let dir = title.data_dir().join("Weapons/Loadouts");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("First.json"), "{}").unwrap();
        let second = dir.join("Second.json");
        fs::write(&second, "{}").unwrap();

        title.press(VK_F7);
        search_menu(&title, "save current loadout");
        title.press(VK_RETURN);
        title.press(VK_UP);
        assert!(title.draw().texts().contains(&"3 / 3"));
        search_menu(&title, "repair");
        fs::remove_file(second).unwrap();
        title.press(VK_BACK);
        let draw = title.draw();
        assert!(draw.texts().contains(&"2 / 2"));
        assert!(draw.texts().contains(&"First"));
        assert!(!draw.texts().contains(&"Second"));
    }

    #[test]
    fn menu_search_shows_action_feedback_over_the_default_instructions() {
        let title = Title::start::<Menyoo>();
        title.world().waypoint = None;
        title.press(VK_F7);
        search_menu(&title, "repair");
        assert!(
            title
                .draw()
                .texts()
                .contains(&"Select a result to jump to its menu option")
        );
        title.press(VK_F6);
        let draw = title.draw();
        assert!(draw.texts().contains(&"Search Results"));
        assert!(draw.texts().contains(&"Set a waypoint first"));
    }

    #[test]
    fn favorites_migrate_renamed_rows_and_deduplicate_merged_rows() {
        let title = Title::start::<Menyoo>();
        let path = title.data_dir().join(FAVORITES_FILE);
        fs::write(
            &path,
            concat!(
                "Vehicle\tRepair Vehicle\n",
                "Vehicle\tClean Vehicle\n",
                "Vehicle\tRepair + Clean Vehicle\n",
                "Health & Recovery\tNever Drown\n",
                "Health & Recovery\tInfinite Breath\n",
            ),
        )
        .unwrap();
        let pins = load_favorites(&path).unwrap();
        assert_eq!(
            pins.iter()
                .map(|pin| (pin.page.title(), pin.label))
                .collect::<Vec<_>>(),
            [
                ("Vehicle", "Repair + Clean Vehicle"),
                ("Health & Recovery", "Unlimited Breath"),
            ]
        );
    }

    #[test]
    fn infinite_cores_stays_off_when_survival_core_is_unavailable() {
        let title = Title::builder()
            .host(|host| host.title_timestamp = 0)
            .start::<Menyoo>();
        title.answer("0x376D4AEC811ACEE7", |_| [0]);
        for vk in [
            VK_F7, VK_DOWN, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        for _ in 0..14 {
            title.press(VK_DOWN);
        }
        title.press(VK_RETURN);
        let draw = title.draw();
        assert!(
            draw.texts()
                .contains(&"Core controls are unavailable on this title build")
        );
        assert!(draw.texts().contains(&"OFF"));
        assert!(!draw.texts().contains(&"ON"));
    }

    #[test]
    fn delete_loadout_page_is_reachable_and_deletes_the_selected_loadout() {
        let title = Title::start::<Menyoo>();
        title.answer("0xBA8D5AFA8221D032", |_| [0]);
        title.answer("0xA4B340BDB0255DE6", |_| [0]);
        let dir = title.data_dir().join("Weapons").join("Loadouts");
        fs::create_dir_all(&dir).unwrap();
        let loadout = dir.join("Test.json");
        fs::write(&loadout, "{}").unwrap();
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        let draw = title.draw();
        assert!(draw.texts().contains(&"Delete Loadout"));
        assert!(draw.texts().contains(&"Test"));
        title.press(VK_RETURN);
        assert!(title.draw().texts().contains(&"Loadout deleted"));
        assert!(!loadout.exists());
        title.press(VK_BACK);
        assert!(title.draw().texts().contains(&"Weapons"));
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
        for vk in [
            VK_F7, VK_UP, VK_UP, VK_RETURN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN,
            VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_RETURN,
        ] {
            title.press(vk);
        }
        assert!(title.draw().texts().contains(&"Ammo refilled"));
    }
}
