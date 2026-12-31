use pengvin_kit::Entity;
use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::{Game, Player, Vec3, Vehicle};

const REQUEST_COLLISION: u64 = 0x9D5F_CC36_F5C8_DF0E;
const START_SHAPE_TEST: u64 = 0x5CE1_AA79_C886_F927;
const GET_SHAPE_TEST_RESULT: u64 = 0xAEF7_04E2_1217_5383;
const SET_ENTITY_COORDS_NO_OFFSET: u64 = 0x53E2_5C7A_DC65_CCAE;
const GROUND_FLAGS: u64 = 0x11;
const FOOT_CLEARANCE: f32 = 0.85;
const VEHICLE_CLEARANCE: f32 = 0.65;
const FOOT_TIMEOUT: f64 = 4.0;
const VEHICLE_TIMEOUT: f64 = 6.5;

#[derive(Clone, Copy)]
pub(crate) enum Mode {
    Ground,
    PreferLocalFloor,
    Exact,
}

#[derive(Clone, Copy)]
struct Origin {
    player: [u64; 2],
    at: Vec3,
    heading: Option<f32>,
}

#[derive(Default)]
pub(crate) struct ReturnLatch(Option<Origin>);

impl ReturnLatch {
    pub(crate) fn return_to_origin(
        &mut self,
        natives: Natives,
        player: Player,
    ) -> Result<(), &'static str> {
        let origin = self.0.ok_or("Teleport first to set a return location")?;
        if player.cells() != origin.player || player.is_dead() {
            return Err("Return to the character who teleported first");
        }
        let vehicle = player.vehicle().filter(|vehicle| vehicle.exists());
        let entity = vehicle.as_deref().unwrap_or(&player);
        set_transform(natives, entity, origin.at, origin.heading)?;
        self.0 = None;
        Ok(())
    }
}

pub struct Travel {
    player: [u64; 2],
    vehicle: Option<[u64; 2]>,
    target: Vec3,
    heading: Option<f32>,
    elapsed: f64,
    collision_after: f64,
}

#[repr(C, align(16))]
struct AlignedVec3([f32; 4]);

#[repr(C, align(16))]
struct AlignedHandle([u64; 2]);

#[repr(C, align(16))]
struct AlignedScalar([u64; 2]);

#[derive(Clone, Copy)]
enum Probe {
    Hit(f32),
    Miss,
    Unsupported,
}

fn pack(at: Vec3) -> [u64; 2] {
    [
        u64::from(at.x.to_bits()) | (u64::from(at.y.to_bits()) << 32),
        u64::from(at.z.to_bits()),
    ]
}

fn finite(at: Vec3) -> bool {
    at.x.is_finite() && at.y.is_finite() && at.z.is_finite()
}

pub(crate) fn format_coordinates(at: Vec3) -> String {
    format!("{:.1}, {:.1}, {:.1}", at.x, at.y, at.z)
}

pub(crate) fn parse_coordinates(text: &str) -> Result<Vec3, &'static str> {
    fn parse<'a>(mut parts: impl Iterator<Item = &'a str>) -> Option<Vec3> {
        let mut axis = || parts.next()?.parse::<f32>().ok();
        let at = Vec3::new(axis()?, axis()?, axis()?);
        (parts.next().is_none() && finite(at)).then_some(at)
    }

    if text.contains(',') {
        parse(text.split(',').map(str::trim))
    } else {
        parse(text.split_whitespace())
    }
    .ok_or("Enter three finite coordinates: X, Y, Z")
}

fn ground(game: Game, target: Vec3) -> Option<f32> {
    let probes = [target.z.max(1000.0), target.z + 600.0, target.z + 120.0];
    probes
        .into_iter()
        .find_map(|z| game.ground_below(Vec3::new(target.x, target.y, z)))
}

fn raycast_once(natives: Natives, from: Vec3, to: Vec3) -> Probe {
    let [from_xy, from_z] = pack(from);
    let [to_xy, to_z] = pack(to);
    let args = [from_xy, from_z, to_xy, to_z, GROUND_FLAGS, 0, 0, 4];
    // SAFETY: verified 1.0.2.1 shape-test probe takes two Vec3 values, flags, an ignored
    // entity handle and an option/type integer.
    let Some([shape]) = (unsafe { natives.call::<1>(START_SHAPE_TEST, &args) }) else {
        return Probe::Unsupported;
    };
    if shape as u32 == 0 {
        // The script-shape API did not create a test; let the caller use its height fallback.
        return Probe::Unsupported;
    }
    let mut did_hit = AlignedScalar([0; 2]);
    let mut coords = AlignedVec3([f32::NAN; 4]);
    let mut normal = AlignedVec3([f32::NAN; 4]);
    let mut entity = AlignedHandle([0; 2]);
    let result_args = [
        shape,
        (&raw mut did_hit) as u64,
        coords.0.as_mut_ptr() as u64,
        normal.0.as_mut_ptr() as u64,
        entity.0.as_mut_ptr() as u64,
        0,
    ];
    // SAFETY: every out-pointer targets a live 16-byte aligned buffer for the duration of the call.
    let Some([status]) = (unsafe { natives.call::<1>(GET_SHAPE_TEST_RESULT, &result_args) }) else {
        return Probe::Unsupported;
    };
    if status as u32 != 2 || did_hit.0[0] as u32 == 0 {
        return Probe::Miss;
    }
    let z = coords.0[2];
    if z.is_finite() && (-300.0..=2000.0).contains(&z) {
        Probe::Hit(z)
    } else {
        Probe::Miss
    }
}

fn raydown(natives: Natives, target: Vec3, start_z: f32, length: f32) -> Probe {
    let from = Vec3::new(target.x, target.y, start_z.clamp(-200.0, 1400.0));
    let to = Vec3::new(target.x, target.y, from.z - length.clamp(40.0, 600.0));
    raycast_once(natives, from, to)
}

fn raycast_ground(natives: Natives, game: Game, target: Vec3) -> Probe {
    // Mirror Menyoo's short downward probes: start just above the heightmap estimate with a
    // 140-260 m ray, then widen the window if terrain/roofs sit higher than that estimate.
    // A map waypoint's own Z is not ground height, so never use it to lift the probe origin.
    let base = ground(game, target).unwrap_or(0.0);
    let first = raydown(natives, target, base + 40.0, 220.0);
    match first {
        Probe::Hit(z) => Probe::Hit(z),
        Probe::Unsupported => Probe::Unsupported,
        Probe::Miss => match raydown(natives, target, base + 180.0, 550.0) {
            Probe::Hit(z) => Probe::Hit(z),
            // The first ray proved the shape-test API exists; a later failure means no hit yet.
            Probe::Miss | Probe::Unsupported => Probe::Miss,
        },
    }
}

fn local_floor(natives: Natives, target: Vec3) -> Option<f32> {
    if target.z >= 350.0 {
        return None;
    }
    let start = target.z + 1.5;
    match raycast_once(
        natives,
        Vec3::new(target.x, target.y, start),
        Vec3::new(target.x, target.y, start - 5.5),
    ) {
        Probe::Hit(z) if (target.z - 4.0..=start).contains(&z) => Some(z),
        _ => None,
    }
}

fn resolve_ground(natives: Natives, game: Game, target: Vec3) -> Probe {
    match raycast_ground(natives, game, target) {
        // A real shape-test response is authoritative. Do not use the cached heightmap/ground
        // query when collision has not streamed at the destination, or the player lands under it.
        Probe::Hit(z) => Probe::Hit(z),
        Probe::Miss => Probe::Miss,
        Probe::Unsupported => ground(game, target).map_or(Probe::Miss, Probe::Hit),
    }
}

fn set_transform(
    natives: Natives,
    entity: &Entity,
    at: Vec3,
    heading: Option<f32>,
) -> Result<(), &'static str> {
    let [lo, hi] = entity.cells();
    let [xy, z] = pack(at);
    // SAFETY: the pinned SDK takes two entity cells, two Vec3 cells, three flags and a float.
    if !unsafe { natives.call_void(SET_ENTITY_COORDS_NO_OFFSET, &[lo, hi, xy, z, 0, 0, 0, 0]) } {
        return Err("Teleport unavailable: the title did not accept the position change");
    }
    if let Some(heading) = heading {
        entity.set_heading(heading);
    }
    entity.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    Ok(())
}

fn place(
    natives: Natives,
    player: Player,
    vehicle: Option<Vehicle>,
    mut at: Vec3,
    heading: Option<f32>,
    on_ground: bool,
    latch: &mut ReturnLatch,
) -> Result<(), &'static str> {
    let entity = vehicle.as_deref().unwrap_or(&player);
    let origin = entity.position().map(|at| Origin {
        player: player.cells(),
        at,
        heading: entity.heading(),
    });
    if on_ground {
        at.z += if vehicle.is_some() {
            VEHICLE_CLEARANCE
        } else {
            FOOT_CLEARANCE
        };
    }
    set_transform(natives, entity, at, heading)?;
    if on_ground && let Some(vehicle) = vehicle {
        let _ = crate::native_actions::upright(natives, vehicle);
    }
    latch.0 = origin;
    Ok(())
}

impl Travel {
    pub(crate) fn begin(
        natives: Natives,
        game: Game,
        player: Player,
        target: Vec3,
        heading: Option<f32>,
        mode: Mode,
        latch: &mut ReturnLatch,
    ) -> Result<Option<Self>, &'static str> {
        if !finite(target) {
            return Err("Teleport coordinates must be finite");
        }
        let vehicle = player.vehicle().filter(|vehicle| vehicle.exists());
        match mode {
            Mode::Exact => {
                place(natives, player, vehicle, target, heading, false, latch)?;
                return Ok(None);
            }
            Mode::PreferLocalFloor => {
                if let Some(floor) = local_floor(natives, target) {
                    let at = Vec3::new(target.x, target.y, floor);
                    place(natives, player, vehicle, at, heading, true, latch)?;
                } else {
                    place(natives, player, vehicle, target, heading, false, latch)?;
                }
                return Ok(None);
            }
            Mode::Ground => {}
        }
        match resolve_ground(natives, game, target) {
            Probe::Hit(z) => {
                place(
                    natives,
                    player,
                    vehicle,
                    Vec3::new(target.x, target.y, z),
                    heading,
                    true,
                    latch,
                )?;
                Ok(None)
            }
            Probe::Miss | Probe::Unsupported => {
                // No scene transition: request collision at the target and poll for its ground
                // height. Wait at the origin instead of moving to an unstreamed heightmap value.
                let _ = unsafe { natives.call_void(REQUEST_COLLISION, &pack(target)) };
                Ok(Some(Self {
                    player: player.cells(),
                    vehicle: vehicle.map(|vehicle| vehicle.cells()),
                    target,
                    heading,
                    elapsed: 0.0,
                    collision_after: 0.1,
                }))
            }
        }
    }

    pub(crate) fn poll(
        &mut self,
        natives: Natives,
        game: Game,
        player: Option<Player>,
        dt: f64,
        latch: &mut ReturnLatch,
    ) -> Option<Result<&'static str, &'static str>> {
        let Some(player) =
            player.filter(|player| player.cells() == self.player && !player.is_dead())
        else {
            return Some(Err("Teleport cancelled: player no longer available"));
        };
        let vehicle = player.vehicle().filter(|vehicle| vehicle.exists());
        if vehicle.map(|vehicle| vehicle.cells()) != self.vehicle {
            return Some(Err("Teleport cancelled: player changed vehicles"));
        }
        let timeout = if self.vehicle.is_some() {
            VEHICLE_TIMEOUT
        } else {
            FOOT_TIMEOUT
        };
        self.elapsed += dt.max(0.0);
        if self.elapsed >= timeout {
            return Some(Err("Destination ground did not load; player was not moved"));
        }
        if self.elapsed >= self.collision_after {
            // SAFETY: requests collision at a finite destination passed as two vector cells.
            let _ = unsafe { natives.call_void(REQUEST_COLLISION, &pack(self.target)) };
            self.collision_after = self.elapsed + 0.1;
        }
        if let Probe::Hit(z) = resolve_ground(natives, game, self.target) {
            let at = Vec3::new(self.target.x, self.target.y, z);
            return Some(
                place(natives, player, vehicle, at, self.heading, true, latch)
                    .map(|()| "Teleported"),
            );
        }
        None
    }

    pub(super) fn stop(&self, _natives: Natives) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_kit::prelude::Kit;
    use pengvin_test::{Title, Vehicle};

    #[test]
    fn coordinate_text_matches_menyoo_and_input_requires_three_finite_numbers() {
        let target = Vec3::new(12.125, -34.25, 0.03125);
        assert_eq!(format_coordinates(target), "12.1, -34.2, 0.0");
        assert_eq!(parse_coordinates("12.125, -34.25, 0.03125"), Ok(target));
        assert_eq!(parse_coordinates("12.125 -34.25 0.03125"), Ok(target));
        for text in [
            "1, 2",
            "1, 2, 3, junk",
            "1, 2, NaN",
            "1e100, 2, 3",
            "1,, 2, 3",
        ] {
            assert!(parse_coordinates(text).is_err(), "{text}");
        }
    }

    #[test]
    fn exact_xyz_keeps_supplied_height_and_rejects_nonfinite_targets() {
        let title = Title::start_with(|_| Ok(()));
        let host = title.host();
        title.answer("0x5CE1AA79C886F927", |_| [1]);
        title.answer("0xAEF704E212175383", |args| {
            // SAFETY: the caller passes aligned writable buffers for the hit flag and coordinates.
            unsafe {
                (args[1] as *mut u32).write(1);
                (args[2] as *mut f32).add(2).write(-0.5);
            }
            [2]
        });

        let mut latch = ReturnLatch::default();
        let start = title.world().player.position;
        let target = Vec3::new(7.09375, -3.625, -0.25);
        title.run(|| {
            let game = host.game();
            let player = game.player().unwrap();
            assert!(
                Travel::begin(
                    host.natives(),
                    game,
                    player,
                    target,
                    None,
                    Mode::Exact,
                    &mut latch
                )
                .unwrap()
                .is_none()
            );
            assert!(
                Travel::begin(
                    host.natives(),
                    game,
                    player,
                    Vec3::new(0.0, 0.0, f32::INFINITY),
                    None,
                    Mode::Exact,
                    &mut latch,
                )
                .is_err()
            );
        });
        assert_eq!(
            title.world().player.position,
            [target.x, target.y, target.z]
        );
        title
            .run(|| latch.return_to_origin(host.natives(), host.game().player().unwrap()))
            .unwrap();
        assert_eq!(title.world().player.position, start);
    }

    #[test]
    fn return_restores_the_occupied_vehicle_origin_and_heading_once() {
        let title = Title::start_with(|_| Ok(()));
        let host = title.host();
        let start = [13.25, -14.75, -2.5];
        let mut vehicle = Vehicle::default();
        vehicle.body.position = start;
        vehicle.body.heading = 0.5;
        title.world().vehicle = Some(vehicle);
        let ped_start = title.world().player.position;
        let mut latch = ReturnLatch::default();
        title.run(|| {
            let game = host.game();
            Travel::begin(
                host.natives(),
                game,
                game.player().unwrap(),
                Vec3::new(1.0, 2.0, 0.0),
                Some(1.5),
                Mode::Exact,
                &mut latch,
            )
            .unwrap();
        });
        assert_eq!(
            title.world().vehicle.as_ref().unwrap().position,
            [1.0, 2.0, 0.0]
        );
        title.run(|| {
            let player = host.game().player().unwrap();
            latch.return_to_origin(host.natives(), player).unwrap();
            assert!(latch.return_to_origin(host.natives(), player).is_err());
        });
        let world = title.world();
        let vehicle = world.vehicle.as_ref().unwrap();
        assert_eq!(vehicle.position, start);
        assert_eq!(vehicle.heading, 0.5);
        assert_eq!(world.player.position, ped_start);
    }

    fn distant_travel(title: &Title, latch: &mut ReturnLatch) -> Travel {
        let host = title.host();
        title.answer("0x5CE1AA79C886F927", |_| [0]);
        title.answer("0x9D5FCC36F5C8DF0E", |_| []);
        title.world().ground = None;
        title.run(|| {
            let game = host.game();
            Travel::begin(
                host.natives(),
                game,
                game.player().unwrap(),
                Vec3::new(123.0, 234.0, 0.0),
                None,
                Mode::Ground,
                latch,
            )
            .unwrap()
            .unwrap()
        })
    }

    #[test]
    fn pending_travel_latches_where_the_player_is_when_collision_loads() {
        let title = Title::start_with(|_| Ok(()));
        let host = title.host();
        let mut latch = ReturnLatch::default();
        let mut travel = distant_travel(&title, &mut latch);
        assert!(latch.0.is_none());
        let moved_while_waiting = [10.25, 42.125, 3.5];
        {
            let mut world = title.world();
            world.player.position = moved_while_waiting;
            world.ground = Some(17.0);
        }
        title.run(|| {
            let game = host.game();
            assert_eq!(
                travel.poll(host.natives(), game, game.player(), 0.2, &mut latch),
                Some(Ok("Teleported"))
            );
        });
        assert_eq!(title.world().player.position, [123.0, 234.0, 17.85]);
        title
            .run(|| latch.return_to_origin(host.natives(), host.game().player().unwrap()))
            .unwrap();
        assert_eq!(title.world().player.position, moved_while_waiting);
    }

    #[test]
    fn pending_ground_travel_cancels_when_entering_or_leaving_a_vehicle() {
        for started_in_vehicle in [false, true] {
            let title = Title::start_with(|_| Ok(()));
            let host = title.host();
            title.world().vehicle = started_in_vehicle.then(Vehicle::default);
            let mut latch = ReturnLatch::default();
            let mut travel = distant_travel(&title, &mut latch);
            let start = title.world().player.position;
            {
                let mut world = title.world();
                world.vehicle = (!started_in_vehicle).then(Vehicle::default);
                world.ground = Some(17.0);
            }

            title.run(|| {
                let game = host.game();
                assert_eq!(
                    travel.poll(host.natives(), game, game.player(), 0.2, &mut latch),
                    Some(Err("Teleport cancelled: player changed vehicles")),
                );
            });
            assert!(title.calls("0x53E25C7ADC65CCAE").is_empty());
            assert_eq!(title.world().player.position, start);
            assert!(latch.0.is_none());
        }
    }

    #[test]
    fn pending_ground_travel_cancels_when_the_vehicle_guid_changes() {
        let title = Title::start_with(|_| Ok(()));
        let host = title.host();
        title.world().vehicle = Some(Vehicle::default());
        let mut latch = ReturnLatch::default();
        let mut travel = distant_travel(&title, &mut latch);

        let mut replacement = pengvin_test::VEHICLE;
        replacement[1] += 1;
        title.answer("0xE5D157829F6B52FE", move |_| replacement);
        title.answer("0xD1F0E9882BD42914", |_| [1]);
        title.world().ground = Some(17.0);
        title.run(|| {
            let game = host.game();
            assert_eq!(
                travel.poll(host.natives(), game, game.player(), 0.2, &mut latch),
                Some(Err("Teleport cancelled: player changed vehicles")),
            );
        });
        assert!(title.calls("0x53E25C7ADC65CCAE").is_empty());
    }

    #[test]
    fn timed_out_or_cancelled_travel_does_not_replace_the_previous_return_location() {
        let title = Title::start_with(|_| Ok(()));
        let host = title.host();
        let start = title.world().player.position;
        let mut latch = ReturnLatch::default();
        title.run(|| {
            let game = host.game();
            Travel::begin(
                host.natives(),
                game,
                game.player().unwrap(),
                Vec3::new(1.0, 2.0, 3.0),
                None,
                Mode::Exact,
                &mut latch,
            )
            .unwrap();
        });

        let mut travel = distant_travel(&title, &mut latch);
        title.run(|| {
            let game = host.game();
            assert_eq!(
                travel.poll(
                    host.natives(),
                    game,
                    game.player(),
                    FOOT_TIMEOUT,
                    &mut latch
                ),
                Some(Err("Destination ground did not load; player was not moved")),
            );
        });
        let mut travel = distant_travel(&title, &mut latch);
        title.run(|| {
            let game = host.game();
            assert_eq!(
                travel.poll(host.natives(), game, None, 0.2, &mut latch),
                Some(Err("Teleport cancelled: player no longer available")),
            );
            latch
                .return_to_origin(host.natives(), game.player().unwrap())
                .unwrap();
        });
        assert_eq!(title.world().player.position, start);
    }
}
