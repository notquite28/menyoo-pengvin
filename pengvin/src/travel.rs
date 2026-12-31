use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::{Game, Player, Vec3};

const REQUEST_COLLISION: u64 = 0x9D5F_CC36_F5C8_DF0E;
const TIMEOUT: f64 = 3.0;

pub struct Travel {
    player: [u64; 2],
    target: Vec3,
    heading: Option<f32>,
    elapsed: f64,
    collision_after: f64,
}

fn cells(at: Vec3) -> [u64; 2] {
    [
        u64::from(at.x.to_bits()) | (u64::from(at.y.to_bits()) << 32),
        u64::from(at.z.to_bits()),
    ]
}

fn ground(game: Game, target: Vec3) -> Option<f32> {
    let probes = [target.z.max(1000.0), target.z + 600.0, target.z + 120.0];
    probes
        .into_iter()
        .find_map(|z| game.ground_below(Vec3::new(target.x, target.y, z)))
}

fn arrive(player: Player, at: Vec3, heading: Option<f32>, settle: bool) {
    if let Some(vehicle) = player.vehicle().filter(|vehicle| vehicle.exists()) {
        vehicle.set_position(at);
        if let Some(heading) = heading {
            vehicle.set_heading(heading);
        }
        vehicle.set_velocity(Vec3::new(0.0, 0.0, if settle { -0.8 } else { 0.0 }));
    } else {
        player.set_position(at);
        if let Some(heading) = heading {
            player.set_heading(heading);
        }
    }
}

impl Travel {
    pub fn begin(
        natives: Natives,
        game: Game,
        player: Player,
        target: Vec3,
        heading: Option<f32>,
    ) -> Result<Option<Self>, &'static str> {
        if target.z > 1.5 {
            arrive(player, target, heading, false);
            return Ok(None);
        }
        if let Some(z) = ground(game, target) {
            arrive(
                player,
                Vec3::new(target.x, target.y, z + 0.5),
                heading,
                true,
            );
            return Ok(None);
        }
        // No scene transition: request collision at the target and poll for its ground
        // height. This matches the fast direct teleport path instead of waiting for a
        // whole scene load.
        let _ = unsafe { natives.call_void(REQUEST_COLLISION, &cells(target)) };
        Ok(Some(Self {
            player: player.cells(),
            target,
            heading,
            elapsed: 0.0,
            collision_after: 0.1,
        }))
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
        if self.elapsed >= TIMEOUT {
            return Some(Err("Destination ground did not load; player was not moved"));
        }
        if self.elapsed >= self.collision_after {
            // SAFETY: requests collision at a finite destination passed as two vector cells.
            let _ = unsafe { natives.call_void(REQUEST_COLLISION, &cells(self.target)) };
            self.collision_after = self.elapsed + 0.1;
        }
        if let Some(z) = ground(game, self.target) {
            arrive(
                player,
                Vec3::new(self.target.x, self.target.y, z + 0.5),
                self.heading,
                true,
            );
            return Some(Ok("Teleported"));
        }
        None
    }

    pub(super) fn stop(&self, _natives: Natives) {}
}
