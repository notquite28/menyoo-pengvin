use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::{Game, Player, Vec3};

const REQUEST_COLLISION: u64 = 0x9D5F_CC36_F5C8_DF0E;
const START_SHAPE_TEST: u64 = 0x5CE1_AA79_C886_F927;
const GET_SHAPE_TEST_RESULT: u64 = 0xAEF7_04E2_1217_5383;
const GROUND_FLAGS: u64 = 0x11;
const FOOT_CLEARANCE: f32 = 0.85;
const VEHICLE_CLEARANCE: f32 = 0.65;
const FOOT_TIMEOUT: f64 = 4.0;
const VEHICLE_TIMEOUT: f64 = 6.5;

pub struct Travel {
    player: [u64; 2],
    target: Vec3,
    heading: Option<f32>,
    elapsed: f64,
    collision_after: f64,
    timeout: f64,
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

fn cells(at: Vec3) -> [u64; 2] {
    pack(at)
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
    let args = [
        from_xy,
        from_z,
        to_xy,
        to_z,
        GROUND_FLAGS,
        0,
        0,
        4,
    ];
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

fn place_exact(player: Player, at: Vec3, heading: Option<f32>) {
    if let Some(vehicle) = player.vehicle().filter(|vehicle| vehicle.exists()) {
        vehicle.set_position(at);
        if let Some(heading) = heading {
            vehicle.set_heading(heading);
        }
        vehicle.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    } else {
        player.set_position(at);
        if let Some(heading) = heading {
            player.set_heading(heading);
        }
        player.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    }
}

fn place_on_ground(
    natives: Natives,
    player: Player,
    at: Vec3,
    heading: Option<f32>,
) {
    if let Some(vehicle) = player.vehicle().filter(|vehicle| vehicle.exists()) {
        let target = Vec3::new(at.x, at.y, at.z + VEHICLE_CLEARANCE);
        vehicle.set_position(target);
        if let Some(heading) = heading {
            vehicle.set_heading(heading);
        }
        vehicle.set_velocity(Vec3::new(0.0, 0.0, 0.0));
        let _ = crate::native_actions::upright(natives, vehicle);
    } else {
        let target = Vec3::new(at.x, at.y, at.z + FOOT_CLEARANCE);
        player.set_position(target);
        if let Some(heading) = heading {
            player.set_heading(heading);
        }
        player.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    }
}

impl Travel {
    pub fn begin(
        natives: Natives,
        game: Game,
        player: Player,
        target: Vec3,
        heading: Option<f32>,
        exact: bool,
    ) -> Result<Option<Self>, &'static str> {
        if exact {
            if let Some(floor) = local_floor(natives, target) {
                place_on_ground(
                    natives,
                    player,
                    Vec3::new(target.x, target.y, floor),
                    heading,
                );
            } else {
                place_exact(player, target, heading);
            }
            return Ok(None);
        }
        match resolve_ground(natives, game, target) {
            Probe::Hit(z) => {
                place_on_ground(
                    natives,
                    player,
                    Vec3::new(target.x, target.y, z),
                    heading,
                );
                Ok(None)
            }
            Probe::Miss | Probe::Unsupported => {
                // No scene transition: request collision at the target and poll for its ground
                // height. Wait at the origin instead of moving to an unstreamed heightmap value.
                let _ = unsafe { natives.call_void(REQUEST_COLLISION, &cells(target)) };
                Ok(Some(Self {
                    player: player.cells(),
                    target,
                    heading,
                    elapsed: 0.0,
                    collision_after: 0.1,
                    timeout: if player.vehicle().is_some() {
                        VEHICLE_TIMEOUT
                    } else {
                        FOOT_TIMEOUT
                    },
                }))
            }
        }
    }

    pub fn poll(
        &mut self,
        natives: Natives,
        game: Game,
        player: Option<Player>,
        dt: f64,
    ) -> Option<Result<&'static str, &'static str>> {
        let Some(player) =
            player.filter(|player| player.cells() == self.player && !player.is_dead())
        else {
            return Some(Err("Teleport cancelled: player no longer available"));
        };
        self.elapsed += dt.max(0.0);
        if self.elapsed >= self.timeout {
            return Some(Err("Destination ground did not load; player was not moved"));
        }
        if self.elapsed >= self.collision_after {
            // SAFETY: requests collision at a finite destination passed as two vector cells.
            let _ = unsafe { natives.call_void(REQUEST_COLLISION, &cells(self.target)) };
            self.collision_after = self.elapsed + 0.1;
        }
        if let Probe::Hit(z) = resolve_ground(natives, game, self.target) {
            place_on_ground(
                natives,
                player,
                Vec3::new(self.target.x, self.target.y, z),
                self.heading,
            );
            return Some(Ok("Teleported"));
        }
        None
    }

    pub(super) fn stop(&self, _natives: Natives) {}
}
