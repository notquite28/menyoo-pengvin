use pengvin_kit::pengvin_mod::hooks::Memory;
use pengvin_kit::prelude::{Host, Player};

// Menyoo's installed 1.0.2.1 Scarlett RVA map. The PE timestamp and image size
// identify the title that owns these data fields and internal functions.
const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const TITLE_IMAGE_SIZE: u32 = 0x0B06_D000;
const BUILD_ERROR: &str = "World controls require the GTA VI 1.0.2.1 Scarlett title";

struct Title {
    base: usize,
    memory: Memory,
}

impl Title {
    fn new(host: Host) -> Result<Self, &'static str> {
        let base = host.title_base();
        if host.title_timestamp() != TITLE_TIMESTAMP
            || host.title_image_size() != TITLE_IMAGE_SIZE
            || base == 0
            || base.checked_add(TITLE_IMAGE_SIZE as usize).is_none()
        {
            return Err(BUILD_ERROR);
        }
        if !host.natives().on_script_thread() {
            return Err("World controls must run on the title script thread");
        }
        Ok(Self {
            base,
            memory: host.memory(),
        })
    }

    fn read<const N: usize>(&self, rva: usize) -> Option<[u8; N]> {
        bytes(self.memory, self.base + rva)
    }

    fn bool_call(&self, rva: usize, args: &[u64]) -> Result<bool, &'static str> {
        // SAFETY: callers use the known Scarlett BOOL-returning functions with their exact ABI.
        unsafe { self.memory.call_win64(self.base + rva, args) }
            .map(|rax| rax as u8 != 0)
            .map_err(|_| "Could not read the title's mission state")
    }
}

fn bytes<const N: usize>(memory: Memory, addr: usize) -> Option<[u8; N]> {
    let mut data = [0; N];
    memory.read(addr, &mut data).then_some(data)
}

fn ptr(memory: Memory, addr: usize) -> Option<usize> {
    let ptr = usize::from_le_bytes(bytes(memory, addr)?);
    (0x1_0000..0x8000_0000_0000).contains(&ptr).then_some(ptr)
}

const LOADING_CONTEXT: usize = 0x0745_3ED0;
const LOADING_FLAGS: usize = 0x0745_3ED4;
const CHANGING_PLAYER: usize = 0x0A95_15A0;
const SCREEN_FADED_OUT: usize = 0x04F8_62F0;
const UI_APP_RUNNING: usize = 0x0403_21E0;
const LOADING_FRONTEND: u64 = 0xBAAB_6434;
const MISSION_FLAG: usize = 0x09E4_0E38;
const MISSION_REPLAY_FLAGS: usize = 0x014E_AB50;
const EVENT_MANAGER: usize = 0x074F_C240;
const DISPATCH_UI_EVENT: usize = 0x01B9_6760;
const PAUSE_CHANNEL: u32 = 0x01C4_6AD2;
const ITEM_SELECTED: u32 = 0xB841_988C;
const RESTART_STAGE: u32 = 0x1BA4_EF77;

/// Dispatches Menyoo's official Pause Menu Restart Stage event. A successful
/// result means the UI dispatcher accepted the request, not that a reload has finished.
pub(crate) fn restart_checkpoint(host: Host) -> Result<(), &'static str> {
    let title = Title::new(host)?;
    let state_error = "Could not read the title's mission state";
    if u32::from_le_bytes(title.read(LOADING_CONTEXT).ok_or(state_error)?) != 0
        || title.read::<1>(LOADING_FLAGS).ok_or(state_error)?[0] & 1 != 0
        || title.read::<1>(CHANGING_PLAYER).ok_or(state_error)?[0] != 0
        || title.bool_call(SCREEN_FADED_OUT, &[])?
        || title.bool_call(UI_APP_RUNNING, &[LOADING_FRONTEND])?
    {
        return Err("Wait until the current world transition finishes to restart the checkpoint");
    }
    if title.read::<1>(MISSION_FLAG).ok_or(state_error)?[0] == 0 {
        // SAFETY: Menyoo's replay helper takes no arguments and returns a u32 flag word.
        let replay = unsafe {
            title
                .memory
                .call_win64(title.base + MISSION_REPLAY_FLAGS, &[])
        }
        .map_err(|_| state_error)?;
        if replay & 1 == 0 {
            return Err("No active story mission checkpoint");
        }
    }
    let mgr = ptr(title.memory, title.base + EVENT_MANAGER)
        .ok_or("The Pause Menu event manager is unavailable")?;
    if !pause_subscribed(title.memory, mgr) {
        return Err("No active Pause Menu script is listening for checkpoint requests");
    }
    // UiScriptEventPayload is six u32 fields. Only the event type and hash parameter are set.
    let payload = [ITEM_SELECTED, 0, RESTART_STAGE, 0, 0, 0];
    // SAFETY: the subscribed title event manager and Menyoo's documented 24-byte payload
    // are live for this synchronous dispatch call on the script thread.
    let accepted = unsafe {
        title.memory.call_win64(
            title.base + DISPATCH_UI_EVENT,
            &[
                mgr as u64,
                u64::from(PAUSE_CHANNEL),
                payload.as_ptr() as u64,
            ],
        )
    }
    .map_err(|_| "Checkpoint request could not reach the Pause Menu dispatcher")?;
    if accepted as u8 == 0 {
        return Err("The Pause Menu rejected the checkpoint request");
    }
    Ok(())
}

fn pause_subscribed(memory: Memory, mgr: usize) -> bool {
    // Menyoo's UIScriptEventMgr subscription SwissTable: 16 control bytes and
    // sixteen 12-byte slots per 0xd0-byte group. A zero thread id is not a listener.
    let Some(count) = bytes(memory, mgr + 0x38).map(u32::from_le_bytes) else {
        return false;
    };
    let Some(groups) = ptr(memory, mgr + 0x40) else {
        return false;
    };
    (0..count.min(1024) as usize).any(|idx| {
        bytes::<0xd0>(memory, groups + idx * 0xd0).is_some_and(|group| {
            group[..16]
                .iter()
                .zip(group[16..].chunks_exact(12))
                .any(|(&ctrl, slot)| {
                    ctrl & 0x80 == 0
                        && slot[..4] == PAUSE_CHANNEL.to_le_bytes()
                        && slot[8..12] != [0; 4]
                })
        })
    })
}

#[derive(Clone, Copy)]
pub(crate) enum Density {
    Peds,
    Traffic,
}

impl Density {
    const fn index(self) -> usize {
        match self {
            Self::Peds => 0,
            Self::Traffic => 1,
        }
    }
}

// Both pedestrian persistence and per-frame sets are needed. Their shared 0x6dd58a0
// entry is listed once. The last two entries are the traffic/parked engine caps.
const DENSITY_RVAS: [usize; 15] = [
    0x06DD_5870,
    0x06DD_5878,
    0x06DD_58A0,
    0x06DD_5894,
    0x06DD_58B8,
    0x06DD_5880,
    0x06DD_5888,
    0x06DD_588C,
    0x0A4A_7D14,
    0x0A4A_7D2C,
    0x0A4A_7D18,
    0x0A4A_7D20,
    0x0A4A_7D30,
    0x0A4A_7D1C,
    0x0A4A_7D24,
];

#[derive(Clone, Copy)]
struct DensityClaim {
    before: [u8; 4],
    applied: [u8; 4],
}

struct Population {
    desired: [f32; 2],
    claims: [Option<DensityClaim>; DENSITY_RVAS.len()],
}

impl Default for Population {
    fn default() -> Self {
        Self {
            desired: [1.0; 2],
            claims: [None; DENSITY_RVAS.len()],
        }
    }
}

impl Population {
    fn apply(
        &mut self,
        title: &Title,
        values: [Option<f32>; 2],
        paused: bool,
    ) -> Result<(), &'static str> {
        let mut changes = [None; DENSITY_RVAS.len()];
        let mut claims = self.claims;
        for (idx, &rva) in DENSITY_RVAS.iter().enumerate() {
            let value = values[usize::from(idx >= 8)];
            let mut claim = claims[idx];
            if (paused && claim.is_none()) || (!paused && value.is_none()) {
                continue;
            }
            let before = title
                .read(rva)
                .ok_or("A population density global is unreadable")?;
            let after = if paused {
                let saved = claim.take().unwrap();
                if before == saved.applied {
                    saved.before
                } else {
                    before
                }
            } else {
                let value = value.unwrap();
                let after = if idx >= 13 { value.max(1.0) } else { value }.to_le_bytes();
                if value == 1.0 {
                    claim = None;
                } else if before != after {
                    // Do not restore an old value over a newer engine or script write.
                    let baseline = claim
                        .filter(|c| c.applied == before)
                        .map_or(before, |c| c.before);
                    claim = Some(DensityClaim {
                        before: baseline,
                        applied: after,
                    });
                }
                after
            };
            if before != after {
                changes[idx] = Some((before, after));
            }
            claims[idx] = claim;
        }
        for (idx, change) in changes.iter().enumerate() {
            let Some((_, after)) = change else { continue };
            // SAFETY: the image identity and readable f32 population globals were checked above.
            if !unsafe { title.memory.write(title.base + DENSITY_RVAS[idx], after) } {
                let mut restored = true;
                for (prior, change) in changes[..idx].iter().enumerate().rev() {
                    let Some((before, _)) = change else { continue };
                    // SAFETY: this rolls back this operation's own previous write.
                    restored &=
                        unsafe { title.memory.write(title.base + DENSITY_RVAS[prior], before) };
                }
                return Err(if restored {
                    "A population density global is not writable"
                } else {
                    "Population density write failed and could not be fully rolled back"
                });
            }
        }
        self.claims = claims;
        if !paused {
            for (desired, value) in self.desired.iter_mut().zip(values) {
                if let Some(value) = value {
                    *desired = value;
                }
            }
        }
        Ok(())
    }

    fn tick(&mut self, title: &Title, paused: bool) -> Result<(), &'static str> {
        self.apply(title, self.desired.map(|v| (v != 1.0).then_some(v)), paused)
    }
}

#[derive(Default)]
pub(crate) struct WorldOps {
    population: Population,
}

impl WorldOps {
    pub(crate) fn active(&self) -> bool {
        self.population.claims.iter().any(Option::is_some)
            || self.population.desired.iter().any(|&value| value != 1.0)
    }

    pub(crate) fn density(&self, kind: Density) -> f32 {
        self.population.desired[kind.index()]
    }

    pub(crate) fn set_density(
        &mut self,
        host: Host,
        kind: Density,
        value: f32,
    ) -> Result<(), &'static str> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err("Population density must be between 0% and 100%");
        }
        let title = Title::new(host)?;
        let mut values = [None; 2];
        values[kind.index()] = Some(value);
        self.population.apply(&title, values, false)
    }

    pub(crate) fn reset_density(&mut self, host: Host) -> Result<(), &'static str> {
        let title = Title::new(host)?;
        self.population.apply(&title, [Some(1.0); 2], false)?;
        self.population.desired = [1.0; 2];
        Ok(())
    }

    pub(crate) fn tick(
        &mut self,
        host: Host,
        _player: Option<Player>,
        paused: bool,
    ) -> Result<(), &'static str> {
        if !self.active() {
            return Ok(());
        }
        let title = Title::new(host)?;
        self.population.tick(&title, paused)
    }

    pub(crate) fn shutdown(&mut self, host: Host) -> Result<(), &'static str> {
        if !self.active() {
            return Ok(());
        }
        let title = Title::new(host)?;
        self.population.apply(&title, [None; 2], true)?;
        self.population.desired = [1.0; 2];
        Ok(())
    }
}
