use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::*;

// Exact title 1.0.2.1 camera signatures from the SDK's vise_game.hpp.
const CREATE: u64 = 0xD81D_29F4_6746_6460;
const RENDER: u64 = 0x1B6B_D1B0_CCD7_EE98;
const DESTROY: u64 = 0x2802_AEBA_B198_1F49;
const GAMEPLAY_RENDERING: u64 = 0xB7CB_1BED_799F_158E;
const CAM_RENDERING: u64 = 0x3AC9_2C60_BBEA_0759;
const GAMEPLAY_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
const GAMEPLAY_FOV: u64 = 0x3113_91AF_0956_91A5;
const SET_POS: u64 = 0x611B_6219_0611_82BE;
const SET_ROT: u64 = 0xF528_78E6_9C20_597E;
const ANIMATED_CAMERA: u64 = 0x397E_D48C;
const YXZ: u64 = 2;

pub struct Camera {
    id: u64,
    origin: Vec3,
    pos: Vec3,
    rot: Vec3,
}

fn cell(value: f32) -> u64 {
    u64::from(value.to_bits())
}
fn vec_cells(value: Vec3) -> [u64; 2] {
    [cell(value.x) | (cell(value.y) << 32), cell(value.z)]
}
fn float(cell: u64) -> f32 {
    f32::from_bits(cell as u32)
}

impl Camera {
    pub fn start(host: Host) -> Result<Self, &'static str> {
        let natives = host.natives();
        // SAFETY: script-thread query with no arguments and one BOOL result.
        if !unsafe { natives.call::<1>(GAMEPLAY_RENDERING, &[]) }.is_some_and(|[on]| on as u8 != 0)
        {
            return Err("Wait for the normal gameplay camera");
        }
        let pos = host
            .game()
            .camera_position()
            .ok_or("Camera position unavailable")?;
        // SAFETY: script-thread camera query with an i32 rotation order and two vector result cells.
        let [xy, z] =
            unsafe { natives.call::<2>(GAMEPLAY_ROT, &[YXZ]) }.ok_or("Camera angle unavailable")?;
        let rot = Vec3::new(float(xy), float(xy >> 32), float(z));
        if ![rot.x, rot.y, rot.z].iter().all(|value| value.is_finite()) {
            return Err("Camera angle unavailable");
        }
        // SAFETY: script-thread query with no arguments and one float result.
        let fov = unsafe { natives.call::<1>(GAMEPLAY_FOV, &[]) }
            .map(|[fov]| float(fov))
            .filter(|fov| (1.0..=130.0).contains(fov))
            .ok_or("Camera FOV unavailable")?;
        let [pxy, pz] = vec_cells(pos);
        let [rxy, rz] = vec_cells(rot);
        // SAFETY: type hash, position, rotation in radians, FOV in degrees, active, and i32 order.
        let [id] = unsafe {
            natives.call::<1>(
                CREATE,
                &[ANIMATED_CAMERA, pxy, pz, rxy, rz, cell(fov), 1, YXZ],
            )
        }
        .filter(|[id]| *id as i32 > 0)
        .ok_or("Game refused the scripted camera")?;
        let camera = Self {
            id: id & u64::from(u32::MAX),
            origin: pos,
            pos,
            rot,
        };
        if !Self::render(natives, true) {
            camera.destroy(natives);
            return Err("Game refused to render the scripted camera");
        }
        Ok(camera)
    }

    fn render(natives: Natives, display: bool) -> bool {
        // SAFETY: script-thread render toggle, no easing, relative if paused, remaining options off.
        unsafe { natives.call_void(RENDER, &[display.into(), 0, 0, 1, 0, 0]) }
    }

    pub fn rendering(&self, natives: Natives) -> bool {
        // SAFETY: script-thread query with an owned i32 camera handle and one BOOL result.
        unsafe { natives.call::<1>(CAM_RENDERING, &[self.id]) }
            .is_some_and(|[value]| value as u8 != 0)
    }

    pub fn stop(self, natives: Natives) {
        if self.rendering(natives) {
            Self::render(natives, false);
        }
        self.destroy(natives);
    }

    fn destroy(self, natives: Natives) {
        // SAFETY: an i32 camera handle returned by CREATE, and the documented trailing BOOL.
        let _ = unsafe { natives.call_void(DESTROY, &[self.id, 0]) };
    }

    pub fn controls(&mut self, host: Host, dt: f64) {
        let input = host.input();
        if !input.window_focused() {
            return;
        }
        input.block_title(BLOCK_KEYBOARD | BLOCK_MOUSE | BLOCK_ALL_PAD);
        let axis = |plus, minus| {
            (i8::from(input.is_key_down(plus)) - i8::from(input.is_key_down(minus))) as f32
        };
        let dt = dt.clamp(0.0, 0.05) as f32;
        let natives = host.natives();
        let yaw = axis(VK_LEFT, VK_RIGHT) * dt;
        let pitch = axis(VK_UP, VK_DOWN) * dt;
        if yaw != 0.0 || pitch != 0.0 {
            let rot = Vec3::new(
                (self.rot.x + pitch).clamp(-1.55, 1.55),
                self.rot.y,
                self.rot.z + yaw,
            );
            let [xy, z] = vec_cells(rot);
            // SAFETY: owned camera, two radians vector cells, i32 rotation order, and dirty BOOL.
            if unsafe { natives.call_void(SET_ROT, &[self.id, xy, z, YXZ, 1]) } {
                self.rot = rot;
            }
        }
        let forward = axis(VK_W, VK_S);
        let right = axis(VK_D, VK_A);
        let up = axis(VK_E, VK_Q);
        if forward == 0.0 && right == 0.0 && up == 0.0 {
            return;
        }
        let speed = if input.is_key_down(VK_SHIFT) {
            18.0
        } else {
            5.0
        } * dt;
        let (sin, cos) = self.rot.z.sin_cos();
        let pos = Vec3::new(
            self.pos.x + (right * cos - forward * sin) * speed,
            self.pos.y + (right * sin + forward * cos) * speed,
            self.pos.z + up * speed,
        );
        if pos.distance(self.origin) <= 80.0 {
            let [xy, z] = vec_cells(pos);
            // SAFETY: owned camera, two position vector cells, and dirty BOOL.
            if unsafe { natives.call_void(SET_POS, &[self.id, xy, z, 1]) } {
                self.pos = pos;
            }
        }
    }
}
