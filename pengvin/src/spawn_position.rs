use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::pengvin_mod::vehicles::{Vehicle, VehicleCategory};
use pengvin_kit::prelude::{Game, Player, Vec3};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Road,
    Aircraft,
    Boat,
    Trailer,
    Rail,
}

impl Placement {
    pub fn for_vehicle(vehicle: &Vehicle) -> Self {
        if vehicle.is_boat() {
            Self::Boat
        } else if vehicle.is_aircraft() {
            Self::Aircraft
        } else if matches!(
            vehicle.model,
            "freight"
                | "freightcar"
                | "freightgrain"
                | "metrotrain2"
                | "tankercar"
                | "train"
                | "traincar2"
        ) {
            Self::Rail
        } else if vehicle.category == VehicleCategory::TrailersTrains
            || matches!(vehicle.model, "baletrailer" | "graintrailer")
        {
            Self::Trailer
        } else {
            Self::Road
        }
    }

    pub fn can_seat(self) -> bool {
        !matches!(self, Self::Trailer | Self::Rail)
    }

    pub fn target(
        self,
        game: Game,
        natives: Natives,
        player: Player,
        vehicle: &Vehicle,
    ) -> Result<(Vec3, f32), &'static str> {
        if player.is_dead() || !player.is_on_foot() || player.is_swimming() {
            return Err(if self == Self::Boat {
                "Stand on shore or a dock and face the water"
            } else {
                "Stand on foot on dry ground"
            });
        }
        let from = player.position().ok_or("Player position unavailable")?;
        let heading = player
            .heading()
            .filter(|angle| angle.is_finite())
            .ok_or("Player heading unavailable")?;
        let (sin, cos) = heading.sin_cos();
        let point = |forward: f32, side: f32, z| {
            Vec3::new(
                from.x - sin * forward + cos * side,
                from.y + cos * forward + sin * side,
                z,
            )
        };
        let probe = |forward, side| point(forward, side, from.z + 3.0);
        let ground = |at| game.ground_below(at).filter(|z| (z - from.z).abs() <= 3.0);
        let target = match self {
            Self::Boat => {
                let mut found = None;
                for distance in [10.0, 18.0, 26.0] {
                    let at = probe(distance, 0.0);
                    if let Some(water) =
                        water_height(natives, at).filter(|z| (z - from.z).abs() <= 6.0)
                        && game.ground_below(at).is_none_or(|bed| water - bed >= 0.75)
                    {
                        found = Some(point(distance, 0.0, water + 0.3));
                        break;
                    }
                }
                found.ok_or("Face open water from shore or a dock")?
            }
            Self::Aircraft => {
                let (half_width, half_length) = aircraft_footprint(natives, vehicle);
                let distance = (half_length + 5.0).max(12.0);
                let clear = "Face a wide, level stretch of dry ground for the aircraft";
                let centre = probe(distance, 0.0);
                let height = ground(centre).ok_or(clear)?;
                if water_height(natives, centre).is_some_and(|water| water >= height) {
                    return Err(clear);
                }
                for forward in [distance - half_length, distance + half_length] {
                    for side in [-half_width, half_width] {
                        if !ground(probe(forward, side)).is_some_and(|z| (z - height).abs() <= 1.0)
                        {
                            return Err(clear);
                        }
                    }
                }
                point(distance, 0.0, height + 1.0)
            }
            Self::Road | Self::Trailer | Self::Rail => {
                let distance = match self {
                    Self::Road => 6.0,
                    Self::Trailer => 12.0,
                    _ => {
                        let cells = player.cells();
                        // SAFETY: IS_ENTITY_ON_TRAIN_TRACK takes a live entity's two cells.
                        if !unsafe { natives.call::<1>(0x4B42_F2AA_7A85_34F5, &cells) }
                            .is_some_and(|[on_track]| on_track as u8 != 0)
                        {
                            return Err("Stand on a clear straight track and face along the rails");
                        }
                        18.0
                    }
                };
                let height =
                    ground(probe(distance, 0.0)).ok_or("Face a clear stretch of ground")?;
                point(distance, 0.0, height + 0.3)
            }
        };
        Ok((target, heading))
    }
}

fn water_height(natives: Natives, at: Vec3) -> Option<f32> {
    let [xy, z] = crate::native_actions::vec3_cells(at);
    // SAFETY: 1.0.2.1 GET_WATER_HEIGHT_NO_WAVES takes a packed position and an aligned float out-slot.
    // The slot is an eight-byte cell because native out-arguments must be at least eight-byte aligned.
    let mut out = u64::from(f32::NAN.to_bits());
    let [found] =
        unsafe { natives.call::<1>(0x5D9D_3FC0_230C_96F5, &[xy, z, &mut out as *mut u64 as u64]) }?;
    let height = f32::from_bits(out as u32);
    (found as u8 != 0 && height.is_finite()).then_some(height)
}

fn aircraft_footprint(natives: Natives, vehicle: &Vehicle) -> (f32, f32) {
    #[repr(align(16))]
    struct NativeVec([f32; 4]);
    let mut min = NativeVec([f32::NAN; 4]);
    let mut max = NativeVec([f32::NAN; 4]);
    // SAFETY: GET_MODEL_DIMENSIONS takes the full model key and two aligned packed vectors.
    let read = unsafe {
        natives.call_void(
            0x2FAB_5818_2347_222A,
            &[
                vehicle.key,
                min.0.as_mut_ptr() as u64,
                max.0.as_mut_ptr() as u64,
            ],
        )
    };
    if read && (0..2).all(|i| min.0[i].is_finite() && max.0[i].is_finite() && max.0[i] > min.0[i]) {
        return (
            min.0[0].abs().max(max.0[0].abs()),
            min.0[1].abs().max(max.0[1].abs()),
        );
    }
    // Some model bounds are unavailable until the host streams the vehicle. Use wider clearance
    // for fixed-wing aircraft rather than placing an unloaded model at the road-vehicle distance.
    if vehicle.category == VehicleCategory::Planes || vehicle.model == "lazer" {
        (20.0, 24.0)
    } else {
        (9.0, 10.0)
    }
}
