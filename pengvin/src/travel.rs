use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::{Game, Player, Vec3};

// Title 1.0.2.1 ABI: see the Streaming wrappers in the PengVIn VISE SDK.
const SCENE_ACTIVE: u64 = 0x3888_A0D5_30BA_20AF;
const SCENE_START: u64 = 0x40D0_E830_AEC0_755A;
const SCENE_LOADED: u64 = 0xA3F8_F868_F6F6_08E4;
const SCENE_STOP: u64 = 0x63C1_863C_A574_FEE6;
const REQUEST_COLLISION: u64 = 0x9D5F_CC36_F5C8_DF0E;
const TIMEOUT: f64 = 8.0;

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

fn check(natives: Natives, hash: u64) -> Option<bool> {
    // SAFETY: only used for no-argument streaming queries on the script thread.
    unsafe { natives.call::<1>(hash, &[]) }.map(|[value]| value as u8 != 0)
}

fn ground(game: Game, target: Vec3) -> Option<f32> {
    game.ground_below(Vec3::new(target.x, target.y, target.z + 120.0))
        .or_else(|| game.ground_below(Vec3::new(target.x, target.y, (target.z + 600.0).max(600.0))))
}

fn arrive(player: Player, target: Vec3, z: f32, heading: Option<f32>) {
    player.set_position(Vec3::new(target.x, target.y, z + 0.5));
    if let Some(heading) = heading {
        player.set_heading(heading);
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
        if let Some(z) = ground(game, target) {
            arrive(player, target, z, heading);
            return Ok(None);
        }
        match check(natives, SCENE_ACTIVE) {
            Some(false) => {}
            Some(true) => return Err("The game is already loading another scene"),
            None => return Err("Destination streaming is unavailable"),
        }
        let [xy, z] = cells(target);
        // SAFETY: destination vector, positive float radius, zero flags; returns a BOOL.
        let started =
            unsafe { natives.call::<1>(SCENE_START, &[xy, z, u64::from(128.0_f32.to_bits()), 0]) }
                .is_some_and(|[started]| started as u8 != 0);
        if !started {
            return Err("The game did not start loading the destination");
        }
        Ok(Some(Self {
            player: player.cells(),
            target,
            heading,
            elapsed: 0.0,
            collision_after: 0.0,
        }))
    }

    pub fn poll(
        &mut self,
        natives: Natives,
        game: Game,
        player: Option<Player>,
        dt: f64,
    ) -> Option<Result<&'static str, &'static str>> {
        let Some(player) = player.filter(|player| {
            player.cells() == self.player && player.is_on_foot() && !player.is_swimming()
        }) else {
            self.stop(natives);
            return Some(Err(
                "Teleport cancelled: player no longer available on foot",
            ));
        };
        self.elapsed += dt.max(0.0);
        if self.elapsed >= TIMEOUT {
            self.stop(natives);
            return Some(Err("Destination ground did not load; player was not moved"));
        }
        if check(natives, SCENE_ACTIVE) != Some(true) {
            return Some(Err("Destination loading ended before teleport"));
        }
        if self.elapsed >= self.collision_after {
            // SAFETY: requests collision at a finite destination passed as two vector cells.
            let _ = unsafe { natives.call_void(REQUEST_COLLISION, &cells(self.target)) };
            self.collision_after = self.elapsed + 0.1;
        }
        if check(natives, SCENE_LOADED) == Some(true)
            && let Some(z) = ground(game, self.target)
        {
            arrive(player, self.target, z, self.heading);
            self.stop(natives);
            return Some(Ok("Teleported"));
        }
        None
    }

    pub(super) fn stop(&self, natives: Natives) {
        if check(natives, SCENE_ACTIVE) == Some(true) {
            // SAFETY: we started the scene and still own the pending load; no arguments.
            let _ = unsafe { natives.call_void(SCENE_STOP, &[]) };
        }
    }
}
