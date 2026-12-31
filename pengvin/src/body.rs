use pengvin_kit::pengvin_mod::hooks::Memory;
use pengvin_kit::prelude::{Host, Player};

use crate::stock_stats::exact_player_ped;

// Menyoo's installed 1.0.2.1 Scarlett map and expression catalog.
const TITLE_TIMESTAMP: u32 = 1_794_606_036;
const BODY_MORPH_TABLE: usize = 0x09E4_0748;
const BODY_MORPH_COUNT: usize = 0x09E4_0750;
const EXPRESSION_NAMESPACE: u64 = 0x8332_88FB_0000_0000;
const GET_PED_METAPED_DATA: usize = 0x00FE_83B0;
const GET_METAPED_TYPE: usize = 0x0279_9490;
const SET_EXPRESSION: usize = 0x027A_B8D0;
const APPLY_EXPRESSIONS: usize = 0x027A_B9E0;
const GET_METABOLISM: usize = 0x04E7_26B0;
const GET_SCALE: usize = 0x0522_CF70;
const SET_SCALE: usize = 0x0296_88F0;
const CLEAR_SCALE_OVERRIDE: usize = 0x0296_8D40;
const APPLY_SCALE_INNER: usize = 0x0296_8910;
const META_UNAVAILABLE: &str = "Body controls need a loaded human MetaPed";
const TABLE_UNAVAILABLE: &str = "The game's body morph presets are unavailable";
const HEIGHT_UNAVAILABLE: &str = "Player height data is unavailable";

const FAT: [u32; 11] = [
    0x7D60_5FDC,
    0x15D0_A4A8,
    0xDE96_EAB6,
    0x4C36_E931,
    0x8D9F_6ACF,
    0x4FA3_7EEA,
    0x9CED_FC34,
    0x488A_AFC9,
    0xD58E_F471,
    0x8AB1_6CDE,
    0x04C1_466F,
];
const BELLY: u32 = 0x3CE4_43F0;
const MUSCLE: [u32; 12] = [
    0x1342_F586,
    0x2BAE_83F2,
    0x020F_BAE0,
    0x9E38_A73E,
    0xACC9_E540,
    0x9CE1_3CA4,
    0xF499_2B1F,
    0xAF12_3D68,
    0x7F76_781D,
    0x10E5_DBA7,
    0x5E04_6BF7,
    0x38E8_3680,
];
const GRANULAR_ONLY: [u32; 3] = [0x70B0_D600, 0x046F_C973, 0x6771_D74B];

pub(crate) const PRESET_LABELS: [&str; 6] = [
    "Slim / Lean",
    "Athletic / Fit",
    "Shredded / Ripped",
    "Bodybuilder / Strong",
    "Heavy / Stocky",
    "Powerlifter / Broad",
];
// Fat, muscle, definition, scale, in Windows quick-preset order.
const PRESETS: [(f32, f32, f32, f32); PRESET_LABELS.len()] = [
    (-0.55, 0.10, 0.25, 1.00),
    (-0.20, 0.45, 0.75, 1.00),
    (-0.35, 0.75, 1.00, 1.00),
    (0.05, 0.90, 1.35, 1.00),
    (0.65, 0.15, 0.15, 1.00),
    (0.45, 0.85, 1.10, 1.02),
];

pub(crate) const OFFICIAL_PRESET_LABELS: [&str; 16] = [
    "00: Thin",
    "01: Half Thin",
    "02: Regular (Default)",
    "03: Half Heavy",
    "04: Heavy",
    "05: Muscle Thin",
    "06: Muscle",
    "07: Muscle Heavy",
    "08: Belly Thin",
    "09: Belly",
    "10: Belly Muscle",
    "11: Heavy Belly",
    "12: Athletic / Lean Tone",
    "13: Linebacker / Power",
    "14: Mid Muscle",
    "15: Heavy Extreme",
];
// Fat, belly, muscle; these weights augment the corresponding game's channel records.
const OFFICIAL_PRESETS: [(f32, f32, f32); OFFICIAL_PRESET_LABELS.len()] = [
    (-0.55, 0.00, 0.00),
    (-0.30, 0.00, 0.00),
    (0.00, 0.00, 0.00),
    (0.35, 0.18, 0.00),
    (0.65, 0.25, 0.00),
    (-0.45, 0.00, 0.70),
    (0.00, 0.00, 0.80),
    (0.35, 0.00, 0.50),
    (-0.35, 0.45, 0.00),
    (0.15, 0.50, 0.00),
    (0.15, 0.45, 0.70),
    (0.55, 0.65, 0.00),
    (-0.20, 0.00, 0.45),
    (0.45, 0.35, 0.85),
    (0.00, 0.00, 0.45),
    (0.80, 0.70, 0.00),
];

#[derive(Default)]
pub(crate) struct Physique {
    edits: Vec<ModelEdits>,
}

struct ModelEdits {
    model: u64,
    definition: f32,
    vanilla_scale: Option<f32>,
}

impl Physique {
    pub(crate) fn apply_preset(
        &mut self,
        host: Host,
        player: Player,
        index: usize,
    ) -> Result<(), &'static str> {
        let &(fat, muscle, definition, scale) =
            PRESETS.get(index).ok_or("Unknown physique preset")?;
        let ped = MetaPed::open(host, player)?;
        let current = self.edits.iter().position(|edit| edit.model == ped.model);
        let saved_scale = current.and_then(|index| self.edits[index].vanilla_scale);
        let component = (scale != 1.0 || saved_scale.is_some())
            .then(|| ped.metabolism())
            .transpose()?;
        let baseline = match (component, saved_scale) {
            (Some(component), None) => Some(ped.read_scale(component)?),
            (_, baseline) => baseline,
        };
        ped.edit(axes(fat, fat.max(0.0), muscle.max(definition)), true)?;

        let edits = if let Some(index) = current {
            &mut self.edits[index]
        } else {
            self.edits.push(ModelEdits {
                model: ped.model,
                definition,
                vanilla_scale: None,
            });
            self.edits.last_mut().unwrap()
        };
        edits.definition = definition;
        if let (Some(component), Some(vanilla_scale)) = (component, baseline) {
            // Save before the setter so Reset Body can recover from a partially applied edit.
            edits.vanilla_scale = Some(vanilla_scale);
            let restoring = scale == 1.0;
            ped.set_scale(
                component,
                if restoring { vanilla_scale } else { scale },
                restoring,
            )?;
            if restoring {
                edits.vanilla_scale = None;
            }
        }
        Ok(())
    }

    pub(crate) fn apply_official_preset(
        &mut self,
        host: Host,
        player: Player,
        index: usize,
    ) -> Result<(), &'static str> {
        let &(fat, belly, muscle) = OFFICIAL_PRESETS
            .get(index)
            .ok_or("Unknown official body preset")?;
        let ped = MetaPed::open(host, player)?;
        let records = MorphTable::open(&ped)?.weighted_edits(index, ped.is_female()?)?;
        let previous = self.edits.iter().find(|edit| edit.model == ped.model);
        let definition = previous.map_or(0.0, |edit| edit.definition);
        let scaled_on_foot =
            previous.is_some_and(|edit| edit.vanilla_scale.is_some()) && player.vehicle().is_none();
        let component = scaled_on_foot.then(|| ped.metabolism()).transpose()?;
        ped.edit(records.iter().copied(), true)?;
        ped.edit(axes(fat, fat.max(0.0), muscle.max(definition)), true)?;
        // Windows leaves the official belly value in the freshly rebound evaluator.
        ped.set(std::iter::once((BELLY, belly)))?;
        if let Some(component) = component {
            // The rebind recreated height observers. Refresh them at the current custom scale.
            ped.call(
                APPLY_SCALE_INNER,
                &[component as u64],
                "Could not refresh the player's custom height",
            )?;
        }
        Ok(())
    }

    pub(crate) fn reset(&mut self, host: Host, player: Player) -> Result<(), &'static str> {
        let ped = MetaPed::open(host, player)?;
        let mut ids = Vec::from_iter(
            FAT.into_iter()
                .chain(MUSCLE)
                .chain([BELLY])
                .chain(GRANULAR_ONLY),
        );
        MorphTable::open(&ped)?.append_unisex_ids(&mut ids)?;
        let previous = self.edits.iter().position(|edit| edit.model == ped.model);
        let saved_scale = previous.and_then(|index| self.edits[index].vanilla_scale);
        let component = saved_scale.map(|_| ped.metabolism()).transpose()?;
        // Unlike applying a preset, reset lets the rebind copy the model's defaults back in.
        ped.edit(ids.into_iter().map(|id| (id, 0.0)), false)?;
        if let (Some(component), Some(vanilla_scale)) = (component, saved_scale) {
            ped.set_scale(component, vanilla_scale, true)?;
        }
        if let Some(index) = previous {
            self.edits.swap_remove(index);
        }
        Ok(())
    }
}

fn axes(fat: f32, belly: f32, muscle: f32) -> impl Iterator<Item = (u32, f32)> + Clone {
    FAT.into_iter()
        .map(move |id| (id, fat))
        .chain(std::iter::once((BELLY, belly)))
        .chain(MUSCLE.into_iter().map(move |id| (id, muscle)))
}

fn update_expressions(
    mut write: impl FnMut() -> Result<(), &'static str>,
    rebind: impl FnOnce() -> Result<(), &'static str>,
    retain_override: bool,
) -> Result<(), &'static str> {
    write()?;
    rebind()?;
    if retain_override {
        write()?;
    }
    Ok(())
}

struct MetaPed {
    host: Host,
    memory: Memory,
    base: usize,
    ped: usize,
    id: u32,
    model: u64,
    on_foot: bool,
}

impl MetaPed {
    fn open(host: Host, player: Player) -> Result<Self, &'static str> {
        let base = host.title_base();
        let size = host.title_image_size() as usize;
        if base == 0 || host.title_timestamp() != TITLE_TIMESTAMP || size < BODY_MORPH_COUNT + 2 {
            return Err("Body controls are unavailable on this title build");
        }
        let ped = exact_player_ped(host, player)?;
        let memory = host.memory();
        // SAFETY: these title fields are CPU pointers, entity IDs and model hashes (integer bytes).
        let id = unsafe { memory.read_val::<u32>(ped + 0x9C) }.ok_or(META_UNAVAILABLE)?;
        let model_info = read_pointer(memory, ped + 0x20).ok_or(META_UNAVAILABLE)?;
        let model = unsafe { memory.read_val::<u64>(model_info + 0x60) }
            .filter(|&hash| hash != 0)
            .ok_or(META_UNAVAILABLE)?;
        let body = Self {
            host,
            memory,
            base,
            ped,
            id,
            model,
            on_foot: player.vehicle().is_none(),
        };
        if body.call(GET_PED_METAPED_DATA, &[u64::from(id)], META_UNAVAILABLE)? <= 0x10000 {
            return Err(META_UNAVAILABLE);
        }
        // Menyoo checks that the draw handler already exposes a live expression graph.
        let draw = read_pointer(memory, ped + 0x28).ok_or(META_UNAVAILABLE)?;
        let get_graph = read_pointer(memory, draw)
            .and_then(|vtable| read_pointer(memory, vtable + 0x120))
            .filter(|&addr| addr.wrapping_sub(base) < size)
            .ok_or(META_UNAVAILABLE)?;
        // SAFETY: draw-handler vtable slot 0x120 has the verified (handler) -> MetaPed* signature.
        let graph = unsafe { memory.call_win64(get_graph, &[draw as u64]) }
            .map_err(|_| META_UNAVAILABLE)?;
        if graph <= 0x10000 {
            return Err(META_UNAVAILABLE);
        }
        Ok(body)
    }

    fn call(&self, rva: usize, args: &[u64], err: &'static str) -> Result<u64, &'static str> {
        // SAFETY: the image was validated in open and callers use Menyoo's Win64 integer signatures.
        unsafe { self.memory.call_win64(self.base + rva, args) }.map_err(|_| err)
    }

    fn is_female(&self) -> Result<bool, &'static str> {
        Ok(self.call(
            GET_METAPED_TYPE,
            &[self.model],
            "Could not identify the player's body type",
        )? as u8
            == 1)
    }

    fn set(&self, edits: impl Iterator<Item = (u32, f32)>) -> Result<(), &'static str> {
        // The expression value is the third Win64 argument (XMM2), not a bridge integer cell.
        type Set = unsafe extern "win64" fn(usize, u64, f32);
        // SAFETY: SET_EXPRESSION is the verified setter in this title image.
        let set: Set = unsafe { std::mem::transmute(self.base + SET_EXPRESSION) };
        self.host
            .memory_ext()
            .run_guarded(|| {
                for (id, value) in edits {
                    // SAFETY: the resolved player MetaPed and expression namespace are live on the script tick.
                    unsafe { set(self.ped, EXPRESSION_NAMESPACE | u64::from(id), value) };
                }
            })
            .map_err(|_| "Could not write the player's body expressions")
    }

    fn rebind(&self) -> Result<(), &'static str> {
        let error = "Could not rebind the player's body expressions";
        let address = self.ped + 0x32;
        // SAFETY: expression-dirty is bit 0 in this byte; leave the other bits alone.
        let flags = unsafe { self.memory.read_val::<u8>(address) }.ok_or(error)?;
        if flags & 1 == 0 && !unsafe { self.memory.write(address, &[flags | 1]) } {
            return Err(error);
        }
        self.call(APPLY_EXPRESSIONS, &[self.ped as u64], error)
            .map(|_| ())
    }

    fn edit(
        &self,
        edits: impl Iterator<Item = (u32, f32)> + Clone,
        retain_override: bool,
    ) -> Result<(), &'static str> {
        update_expressions(
            || self.set(edits.clone()),
            || self.rebind(),
            retain_override,
        )
    }

    fn metabolism(&self) -> Result<usize, &'static str> {
        let component =
            self.call(GET_METABOLISM, &[u64::from(self.id)], HEIGHT_UNAVAILABLE)? as usize;
        (component > 0x10000)
            .then_some(component)
            .ok_or(HEIGHT_UNAVAILABLE)
    }

    fn read_scale(&self, component: usize) -> Result<f32, &'static str> {
        type Get = unsafe extern "win64" fn(usize) -> f32;
        // SAFETY: the metabolism getter returns f32 in XMM0 in the validated build.
        let get: Get = unsafe { std::mem::transmute(self.base + GET_SCALE) };
        let scale = self
            .host
            .memory_ext()
            .run_guarded(|| unsafe { get(component) })
            .map_err(|_| HEIGHT_UNAVAILABLE)?;
        (0.50..=1.80)
            .contains(&scale)
            .then_some(scale)
            .ok_or(HEIGHT_UNAVAILABLE)
    }

    fn set_scale(&self, component: usize, scale: f32, restore: bool) -> Result<(), &'static str> {
        type Set = unsafe extern "win64" fn(usize, f32);
        let error = "Could not update the player's body height";
        // SAFETY: both the getter field and clear/set signatures are from the validated map.
        let flags = unsafe { self.memory.read_val::<u32>(component + 0x10) }.ok_or(error)?;
        if restore || (self.on_foot && flags & 1 != 0) {
            let clear: Set = unsafe { std::mem::transmute(self.base + CLEAR_SCALE_OVERRIDE) };
            self.host
                .memory_ext()
                .run_guarded(|| unsafe { clear(component, 0.0) })
                .map_err(|_| error)?;
            let duration = unsafe { self.memory.read_val::<f32>(component + 0x3C) }.ok_or(error)?;
            if duration > 0.0
                && !unsafe {
                    self.memory
                        .write(component + 0x3C, &(-1.0f32).to_le_bytes())
                }
            {
                return Err(error);
            }
        }
        let set: Set = unsafe { std::mem::transmute(self.base + SET_SCALE) };
        self.host
            .memory_ext()
            .run_guarded(|| unsafe { set(component, scale) })
            .map_err(|_| error)
    }
}

fn read_pointer(memory: Memory, address: usize) -> Option<usize> {
    // SAFETY: a title pointer is read as an integer through guarded memory.
    unsafe { memory.read_val::<usize>(address) }.filter(|&ptr| ptr > 0x10000)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GameArray {
    _field: u32,
    count: u32,
    address: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EnginePreset {
    _header: u64,
    channels: [GameArray; 3],
    _tail: [u64; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EngineMorph {
    id: u32,
    _field: u32,
    values: GameArray,
}

const _: () = assert!(std::mem::size_of::<EnginePreset>() == 0x48);
const _: () = assert!(std::mem::size_of::<EngineMorph>() == 0x18);

struct MorphTable {
    memory: Memory,
    address: usize,
    count: usize,
}

impl MorphTable {
    fn open(ped: &MetaPed) -> Result<Self, &'static str> {
        let memory = ped.memory;
        let address = read_pointer(memory, ped.base + BODY_MORPH_TABLE).ok_or(TABLE_UNAVAILABLE)?;
        // SAFETY: the preset count is a u16 in the verified map. Menyoo scans at most 64.
        let count = unsafe { memory.read_val::<u16>(ped.base + BODY_MORPH_COUNT) }
            .filter(|&count| count != 0)
            .ok_or(TABLE_UNAVAILABLE)?
            .min(64) as usize;
        Ok(Self {
            memory,
            address,
            count,
        })
    }

    fn preset(&self, index: usize) -> Result<EnginePreset, &'static str> {
        if index >= self.count {
            return Err(TABLE_UNAVAILABLE);
        }
        // SAFETY: this record is made of integer fields only (valid for any byte pattern).
        unsafe { self.memory.read_val(self.address + index * 0x48) }.ok_or(TABLE_UNAVAILABLE)
    }

    fn visit(
        &self,
        channel: GameArray,
        mut visit: impl FnMut(EngineMorph) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        if channel.count >= 128 || (channel.count != 0 && channel.address <= 0x10000) {
            return Err(TABLE_UNAVAILABLE);
        }
        for index in 0..channel.count as usize {
            // SAFETY: EngineMorph is the title's 0x18 byte integer record.
            let morph: EngineMorph =
                unsafe { self.memory.read_val(channel.address + index * 0x18) }
                    .ok_or(TABLE_UNAVAILABLE)?;
            if morph.id != 0 {
                visit(morph)?;
            }
        }
        Ok(())
    }

    fn weighted_edits(&self, index: usize, female: bool) -> Result<Vec<(u32, f32)>, &'static str> {
        let channels = self.preset(index)?.channels;
        let mut edits = Vec::new();
        for channel in [channels[0], channels[if female { 2 } else { 1 }]] {
            self.visit(channel, |morph| {
                let values = morph.values;
                let value = match values.count {
                    0 => 0.0,
                    1..=31 if values.address > 0x10000 => {
                        // SAFETY: the last stored f32 is the applied weight; all bit patterns are valid.
                        unsafe {
                            self.memory
                                .read_val::<f32>(values.address + (values.count as usize - 1) * 4)
                        }
                        .filter(|weight| weight.is_finite())
                        .ok_or(TABLE_UNAVAILABLE)?
                    }
                    _ => return Err(TABLE_UNAVAILABLE),
                };
                edits.push((morph.id, value.clamp(-2.0, 2.5)));
                Ok(())
            })?;
        }
        Ok(edits)
    }

    fn append_unisex_ids(&self, ids: &mut Vec<u32>) -> Result<(), &'static str> {
        for index in 0..self.count {
            self.visit(self.preset(index)?.channels[0], |morph| {
                if !ids.contains(&morph.id) {
                    ids.push(morph.id);
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn preset_survives_model_rebind_but_reset_keeps_model_default() {
        let weight = Cell::new(1.35);
        let rebind = || {
            weight.set(0.1); // The model's default for this expression.
            Ok(())
        };
        let clear = || {
            weight.set(0.0);
            Ok(())
        };
        update_expressions(clear, rebind, false).unwrap();
        assert_eq!(weight.get(), 0.1);

        let set_preset = || {
            weight.set(0.75);
            Ok(())
        };
        update_expressions(set_preset, rebind, true).unwrap();
        assert_eq!(weight.get(), 0.75);
    }

    #[test]
    fn weight_does_not_zero_or_overwrite_the_belly_or_granular_axes() {
        let (fat, belly, muscle) = OFFICIAL_PRESETS[8];
        let edits: std::collections::HashMap<_, _> = axes(fat, belly, muscle).collect();
        assert_eq!(edits[&0xDE96_EAB6], -0.35); // Waist / Love Handles
        assert_eq!(edits[&0x3CE4_43F0], 0.45); // Belly / Stomach Size
        assert_eq!(edits[&0x9E38_A73E], 0.0); // Abs / Core Muscle
        assert!(!edits.contains_key(&0x6771_D74B)); // Buttocks Size
    }
}
