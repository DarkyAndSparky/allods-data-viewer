//! Ships of Cloud Pirates: how a vessel is assembled from parts.
//!
//! The client database describes a ship as an object graph (see [`crate::dbgraph`]). The
//! records and fields read here, with the struct names of the database:
//!
//! ```text
//! VesselResource                 -> DefaultEquipment (at +80 in 1.1.4.11 and 1.2.3.0, +96 in
//!                                1.1.5.32 and 1.1.7.7; +20: array of 12 B entries -> VesselItem)
//! VesselItem                     +24: array of 8 B entries -> VesselComponent; +256: class
//!                                (vessel_weapon_boards, vessel_device_engine, …; hull items have none)
//! VesselComponent                +28: array of 4 B pointers -> its actions (+44 … repeat them)
//!   VesselAttachStaticObjectAction   +44 slot name, +56 -> StaticObject
//!   VesselAttachVisObjectAction      +36 slot name, +80 -> VisObjectTemplate
//!   VesselAttachDeviceAction         +20 -> StaticObject (the item class names the slots)
//!   VesselComponentVisualStatesAction +16: array of 16 B {state name, -> VesselChangeGeometryPresetAction}
//!   VesselChangeGeometryPresetAction +80 flag, +92 -> GeometryPreset, +100/+112/+124 element groups
//!   VesselCannonFireAction           +20, +48, +64 -> action trees (effects and sounds)
//!   VesselCannonAnimationAction      +16, +32 bone names (the aim animation)
//!   VesselDamageVisualAction         +84/+148 FX, +96/+160 -> FMODProject
//!   VesselRelativeSpeedAction        +68 event, +80 -> FMODProject, +88: array of 44 B {+64 event, +76 project}
//! StaticObject                   +28 -> VisObjectTemplate, +20 -> Collision, +108: array of 44 B slots
//! VisObjectTemplate              +96 -> Geometry, +104 -> ParticleAnimation, +148 -> FMODProject,
//!                                +156: array of 68 B clips (+56 -> SkeletalAnimation)
//! Geometry                       +184 node table, +220 elements (see `binding.rs`), +300 slot
//! GeometryPreset                 +36 name, +20: array of 48 B {+0 -> Texture, +12 -> params, +36 element}
//! FMODProject                    +36 .bev path, +20: array of 20 B bank names
//! SoundAction                    +16 slot, +28 FMOD event, +40 -> FMODProject
//! Sound3DAction                  +40 slot, +52 event, +64 -> FMODProject
//! AttachVisObjectAction          +32 slot, +76 -> VisObjectTemplate (an effect)
//! VisActionList / ListAction     action arrays; SoloShipsVisScript +28 -> one action
//! ```
//!
//! A slot entry is 44 bytes: `{name pointer +0 (length +4), f32 position[3] at +12, f32
//! quaternion xyzw at +24, f32 at +40}`. The hull model carries the slot bones (`Slot_Board`,
//! `Slot_Nose`, `Slot_SailsDeck`, `Slot_Tower`, `Slot_Engine`, …) its parts attach to; every
//! part again carries slots (cannon muzzles, cannon mounts) that devices attach to. Status:
//! field offsets verified on the three client databases; the game logic that picks the slots of
//! a device item is not read (the item class is reported instead).

use std::collections::HashSet;

use crate::dbgraph::Graph;
use crate::error::{Error, Result};
use crate::material::parse_material_params_cp;

/// Deepest action tree read.
const MAX_DEPTH: u32 = 12;
/// Most actions and models read for one ship.
const MAX_NODES: usize = 40_000;
/// Size of one slot entry in bytes.
const SLOT_SIZE: u64 = 44;
/// Size of one clip entry of a `VisObjectTemplate` in bytes.
const CLIP_SIZE: u64 = 68;

/// A ship as the database assembles it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ship {
    /// Resource name of the `VesselResource`.
    pub vessel: String,
    /// The equipment the ship is sold with (hull variants, cannons, devices, sails …).
    pub equipment: Vec<Item>,
    /// Effects and sounds of the vessel record itself (death, destruction).
    pub own: Actions,
}

/// One equipment item (`VesselItem`): a hull variant, a weapon, a device or a decoration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Item {
    /// Resource name.
    pub name: String,
    /// Equipment class (`+256`): `vessel_weapon_boards`, `vessel_weapon_forward`,
    /// `vessel_weapon_spell`, `vessel_device_hull`, `vessel_device_engine`, …; hull items and
    /// decorations have none.
    pub class: Option<String>,
    /// What the item adds to the ship.
    pub components: Vec<Component>,
}

/// One part of an item (`VesselComponent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Component {
    /// Resource name of the component; empty for an embedded one.
    pub name: String,
    /// How the part is attached.
    pub attach: Option<Attach>,
    /// Further attach actions of the same component: sails and engines name a slot rig and
    /// the model itself in two actions.
    pub also: Vec<Attach>,
    /// Effects, sounds and animation triggers of the part's actions (cannon fire, damage,
    /// engine and sail loops).
    pub actions: Actions,
    /// Visual states (paint jobs) of the part, each with the material preset it switches to.
    pub states: Vec<State>,
    /// Bones the aim animation of a weapon rotates (`VesselCannonAnimationAction`).
    pub aim_bones: Vec<String>,
}

/// Stores an attach action: the first is the component's main one, the rest go to `also`.
fn push_attach(c: &mut Component, a: Attach) {
    if c.attach.is_none() {
        c.attach = Some(a);
    } else {
        c.also.push(a);
    }
}

/// Where a part goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Attach {
    /// Name of the slot (a bone of the parent model) the part is attached to; `None` for the
    /// root part and for devices (their item class names the slots).
    pub slot: Option<String>,
    /// The struct of the action: `VesselAttachStaticObjectAction`,
    /// `VesselAttachVisObjectAction` or `VesselAttachDeviceAction`.
    pub action: String,
    /// The model.
    pub model: Model,
}

/// A model the renderer draws: a `StaticObject` (collision + template) or a bare template.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    /// `StaticObject` or `VisObjectTemplate`.
    pub kind: String,
    /// Resource name of the static object or template.
    pub name: String,
    /// Resource name of the `VisObjectTemplate`.
    pub template: String,
    /// Resource name of the `Geometry`.
    pub geometry: String,
    /// Resource name of the `ParticleAnimation` (an effect), when the template is one.
    pub particle_animation: Option<String>,
    /// The clips of the template, with the names the `SkeletalAnimation` records carry
    /// (`idle`, `run`, `attack`, …).
    pub clips: Vec<Clip>,
    /// Mount points of the model.
    pub slots: Vec<Slot>,
}

/// An animation clip the template can play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    /// Name stored in the clip record (`+136`).
    pub name: String,
    /// Resource name of the `SkeletalAnimation`.
    pub resource: String,
}

/// A mount point: where a part or an effect attaches.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// Name, such as `Slot_Board`, `CannonMuzzle`, `CannonLeftDown01`.
    pub name: String,
    /// Position in the model space of the owner.
    pub position: [f32; 3],
    /// Rotation as a quaternion (x, y, z, w).
    pub rotation: [f32; 4],
}

/// A visual state of a part (a paint job) and the preset it switches to.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// State name, such as `Color_03` or `Spring2017_01`.
    pub name: String,
    /// The materials the state selects; `None` when the state changes something else.
    pub preset: Option<Preset>,
}

/// A `GeometryPreset`: textures for the elements of a model, by element name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Preset {
    /// Name of the preset record (`Color_01`, `Sails_BG`, …).
    pub name: String,
    /// Element groups the preset action limits the change to (`Items`, `Sails_Pattern` …);
    /// empty when the change applies to every element.
    pub groups: Vec<String>,
    /// One entry per element the preset touches.
    pub entries: Vec<PresetEntry>,
}

/// The material of one element inside a preset.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PresetEntry {
    /// Element name, such as `Board` or `Ropes`.
    pub element: String,
    /// Diffuse texture resource name.
    pub diffuse: Option<String>,
    /// Further textures.
    pub params: PresetParams,
}

/// The texture slots of a `SoloShipsCommonMaterialParams` or `CommonMaterialParams` record.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PresetParams {
    /// Normal map.
    pub bump: Option<String>,
    /// Effect (glow) mask.
    pub effect_mask: Option<String>,
    /// Environment reflection map.
    pub env_reflection: Option<String>,
    /// Environment specular / contour map.
    pub env_specular: Option<String>,
    /// Damage texture.
    pub damage: Option<String>,
    /// Damage mask.
    pub damage_mask: Option<String>,
    /// Colour mask.
    pub color_mask: Option<String>,
}

/// An effect attached to a slot (a cannon shot, smoke, an engine trail).
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    /// Slot the effect attaches to, when the action names one.
    pub slot: Option<String>,
    /// Resource name of the `VisObjectTemplate` of the effect.
    pub template: String,
    /// Resource name of its `ParticleAnimation`.
    pub particle_animation: Option<String>,
    /// Resource name of its `Geometry` (the mesh the particles are drawn with or on).
    pub geometry: Option<String>,
    /// The action that attached it.
    pub action: String,
}

/// A sound the ship plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    /// FMOD event path inside the project, such as `Cannons/Cannon_Common/Small`.
    pub event: String,
    /// Resource name of the `FMODProject`.
    pub project: String,
    /// The `.bev` file of the project.
    pub project_file: Option<String>,
    /// The wave banks (`.bsb`) of the project.
    pub banks: Vec<String>,
    /// Slot the sound is played at, when the action names one.
    pub slot: Option<String>,
    /// The actions that play it.
    pub actions: Vec<String>,
}

/// What the actions of a part do, visually and acoustically.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Actions {
    /// Effects attached by the actions.
    pub effects: Vec<Effect>,
    /// Sounds played by the actions.
    pub sounds: Vec<Sound>,
    /// Clips the actions trigger (fire recoil, death …).
    pub clips: Vec<Clip>,
    /// The struct names of the actions that were read.
    pub kinds: Vec<String>,
}

/// Reads the ship `vessel` (a `VesselResource` resource name, or a case-insensitive part of
/// one) from the object graph.
///
/// # Errors
///
/// Returns an error when no such `VesselResource` exists or the graph is not of the Cloud
/// Pirates family (the root record does not carry the `VesselResource` struct tag).
pub fn read_ship(g: &Graph<'_>, vessel: &str) -> Result<Ship> {
    let root = g
        .find(vessel)
        .or_else(|| {
            g.find_containing(vessel)
                .into_iter()
                .find(|(_, n)| n.ends_with("(VesselResource).xdb"))
                .map(|(id, _)| id)
        })
        .ok_or_else(|| Error::format(format!("{vessel}: no VesselResource with that name")))?;
    if g.struct_name(root) != Some("VesselResource") {
        return Err(Error::format(format!(
            "{vessel}: not a VesselResource record of a Cloud Pirates database"
        )));
    }
    let mut ship = Ship {
        vessel: g.name(root).unwrap_or_default().to_owned(),
        ..Ship::default()
    };
    let mut budget = MAX_NODES;
    // The equipment is found by its type: it sits at +80 in 1.1.4.11 and 1.2.3.0 and at +96 in
    // 1.1.5.32 and 1.1.7.7 (where +72 is the vessel's assistant and +80 an array).
    let extent = g.extent(root);
    let mut targets = g.objects_in(root, extent - root);
    let equipment = targets
        .iter()
        .copied()
        .find(|t| g.struct_name(*t) == Some("DefaultEquipment"));
    if let Some(eq) = equipment
        && let Some((base, bytes)) = g.array(eq + 20)
    {
        for i in 0..budget.min((bytes / 12) as usize) {
            let Some(item) = g.obj(base + (i as u64) * 12) else {
                continue;
            };
            if g.struct_name(item) == Some("VesselItem") {
                ship.equipment.push(read_item(g, item, &mut budget));
            }
        }
    }
    // The vessel's own actions: everything its record points to, except the equipment.
    targets.retain(|t| Some(*t) != equipment);
    ship.own = collect(g, &targets, &mut budget);
    Ok(ship)
}

fn read_item(g: &Graph<'_>, id: u64, budget: &mut usize) -> Item {
    *budget = budget.saturating_sub(1);
    let mut item = Item {
        name: g.name(id).unwrap_or_default().to_owned(),
        class: g.text(id + 256),
        components: Vec::new(),
    };
    // The components: an array of 8 B entries with the pointer first.
    if let Some((base, bytes)) = g.array(id + 24) {
        for i in 0..(bytes / 8).min(*budget as u64) {
            let Some(c) = g.obj(base + i * 8) else {
                continue;
            };
            if g.struct_name(c) == Some("VesselComponent") {
                item.components.push(read_component(g, c, budget));
            }
        }
    }
    item
}

fn read_component(g: &Graph<'_>, id: u64, budget: &mut usize) -> Component {
    *budget = budget.saturating_sub(1);
    let mut c = Component {
        name: g.name(id).unwrap_or_default().to_owned(),
        ..Component::default()
    };
    let extent = g.extent(id);
    // The actions: the array at +28 (4 B pointers), or the typed fields from +44 on.
    let mut actions_ptrs: Vec<u64> = g
        .array(id + 28)
        .map(|(base, bytes)| g.objects_in(base, bytes))
        .unwrap_or_default();
    if actions_ptrs.is_empty() {
        actions_ptrs = g.objects_in(id + 44, extent.saturating_sub(id + 44));
    }
    actions_ptrs.dedup();
    let mut rest = Vec::new();
    for a in actions_ptrs.iter().copied() {
        let Some(kind) = g.struct_name(a).map(str::to_owned) else {
            continue;
        };
        match kind.as_str() {
            "VesselAttachStaticObjectAction" => {
                if let Some(so) = g.obj(a + 56) {
                    push_attach(
                        &mut c,
                        Attach {
                            slot: g.text(a + 44),
                            action: kind.clone(),
                            model: read_static_object(g, so, budget),
                        },
                    );
                }
            }
            "VesselAttachVisObjectAction" => {
                if let Some(t) = g.obj(a + 80) {
                    let mut model = read_template(g, t, budget);
                    model.kind = "VisObjectTemplate".into();
                    model.name = g.name(t).unwrap_or_default().to_owned();
                    push_attach(
                        &mut c,
                        Attach {
                            slot: g.text(a + 36),
                            action: kind.clone(),
                            model,
                        },
                    );
                }
            }
            "VesselAttachDeviceAction" => {
                if let Some(so) = g.obj(a + 20) {
                    push_attach(
                        &mut c,
                        Attach {
                            slot: None,
                            action: kind.clone(),
                            model: read_static_object(g, so, budget),
                        },
                    );
                }
            }
            "VesselComponentVisualStatesAction" => {
                if let Some((base, bytes)) = g.array(a + 16) {
                    for i in 0..(bytes / 16).min(*budget as u64) {
                        let e = base + i * 16;
                        let Some(p) = g.obj(e + 12) else {
                            continue;
                        };
                        if let Some(preset) = read_preset_action(g, p, budget) {
                            c.states.push(State {
                                name: g.text(e).unwrap_or_default(),
                                preset: Some(preset),
                            });
                        }
                    }
                }
            }
            "VesselChangeGeometryPresetAction" => {
                if let Some(preset) = read_preset_action(g, a, budget) {
                    c.states.push(State {
                        name: preset.name.clone(),
                        preset: Some(preset),
                    });
                }
            }
            "VesselChangeVisualStateAction" => c.states.push(State {
                name: g.text(a + 16).unwrap_or_default(),
                preset: None,
            }),
            "VesselCannonAnimationAction" => {
                c.aim_bones = [16, 32].iter().filter_map(|o| g.text(a + o)).collect();
            }
            _ => rest.push((a, kind)),
        }
    }
    let mut actions = collect(g, &rest.iter().map(|(a, _)| *a).collect::<Vec<_>>(), budget);
    // Every action kind met at this level, in order; the kinds met deeper come after them.
    let mut seen: Vec<String> = Vec::new();
    for a in &actions_ptrs {
        if let Some(kind) = g.struct_name(*a)
            && !seen.iter().any(|k| k == kind)
        {
            seen.push(kind.to_owned());
        }
    }
    for kind in actions.kinds.drain(..) {
        if !seen.contains(&kind) {
            seen.push(kind);
        }
    }
    actions.kinds = seen;
    for (a, kind) in &rest {
        // The record layouts that name a sound directly: event string, project pointer 12 B on.
        let fields: &[u64] = match kind.as_str() {
            "VesselRelativeSpeedAction" => &[68, 344],
            "VesselDamageVisualAction" => &[84, 148],
            _ => &[],
        };
        for o in fields {
            if let (Some(event), Some(p)) = (g.text(a + o), g.obj(a + o + 12)) {
                push_sound(g, &mut actions, &event, p, None, kind);
            }
        }
        // The speed action also has a list of 44 B entries {+64 event, +76 project}.
        if kind == "VesselRelativeSpeedAction"
            && let Some((base, bytes)) = g.array(a + 88)
            && bytes % SLOT_SIZE == 0
        {
            for i in 0..(bytes / SLOT_SIZE).min(*budget as u64) {
                let e = base + i * SLOT_SIZE;
                if let (Some(event), Some(p)) = (g.text(e + 64), g.obj(e + 76)) {
                    push_sound(g, &mut actions, &event, p, None, kind);
                }
            }
        }
    }
    c.actions = actions;
    c
}

fn read_static_object(g: &Graph<'_>, id: u64, budget: &mut usize) -> Model {
    *budget = budget.saturating_sub(1);
    let mut model = Model {
        kind: "StaticObject".into(),
        name: g.name(id).unwrap_or_default().to_owned(),
        slots: read_slots(g, id + 108),
        ..Model::default()
    };
    if let Some(t) = g.obj(id + 28) {
        let template = read_template(g, t, budget);
        model.template = template.template.clone();
        model.geometry = template.geometry.clone();
        model.particle_animation = template.particle_animation.clone();
        model.clips = template.clips;
        if model.slots.is_empty() {
            model.slots = template.slots;
        }
    }
    model
}

fn read_template(g: &Graph<'_>, id: u64, budget: &mut usize) -> Model {
    *budget = budget.saturating_sub(1);
    let mut model = Model {
        kind: "VisObjectTemplate".into(),
        name: g.name(id).unwrap_or_default().to_owned(),
        template: g.name(id).unwrap_or_default().to_owned(),
        particle_animation: g.obj_name(id + 104).map(str::to_owned),
        ..Model::default()
    };
    if let Some(geo) = g.obj(id + 96) {
        model.geometry = g.name(geo).unwrap_or_default().to_owned();
        // The clip holders of the template: 68 B entries, the clip pointer at +56.
        if let Some((base, bytes)) = g.array(id + 156)
            && bytes % CLIP_SIZE == 0
        {
            for i in 0..(bytes / CLIP_SIZE).min(*budget as u64) {
                if let Some(clip) = g.obj(base + i * CLIP_SIZE + 56) {
                    push_clip(g, &mut model.clips, clip);
                }
            }
        }
        if model.clips.is_empty()
            && let Some(clip) = g.obj(geo + 20)
        {
            push_clip(g, &mut model.clips, clip);
        }
        if model.slots.is_empty()
            && let Some((base, bytes)) = g.array(geo + 300)
            && bytes % SLOT_SIZE == 0
        {
            for i in 0..(bytes / SLOT_SIZE).min(*budget as u64) {
                if let Some(s) = read_slot(g, base + i * SLOT_SIZE) {
                    model.slots.push(s);
                }
            }
        }
    }
    model
}

fn push_clip(g: &Graph<'_>, clips: &mut Vec<Clip>, id: u64) {
    if g.struct_name(id) != Some("SkeletalAnimation") {
        return;
    }
    let clip = Clip {
        name: g.text(id + 136).unwrap_or_default(),
        resource: g.name(id).unwrap_or_default().to_owned(),
    };
    if !clips.contains(&clip) {
        clips.push(clip);
    }
}

fn read_slots(g: &Graph<'_>, field: u64) -> Vec<Slot> {
    let mut out = Vec::new();
    if let Some((base, bytes)) = g.array(field)
        && bytes % SLOT_SIZE == 0
        && bytes / SLOT_SIZE <= 4096
    {
        for i in 0..bytes / SLOT_SIZE {
            if let Some(s) = read_slot(g, base + i * SLOT_SIZE) {
                out.push(s);
            }
        }
    }
    out
}

/// Reads a slot entry at `at`: name pointer (+0, length +4), position at +12, quaternion at +24
/// and one more float at +40 (1.0 in every slot seen; meaning unknown).
fn read_slot(g: &Graph<'_>, at: u64) -> Option<Slot> {
    let mut position = [0f32; 3];
    let mut rotation = [0f32; 4];
    for (i, v) in position.iter_mut().enumerate() {
        *v = g.float(at + 12 + (i as u64) * 4)?;
    }
    for (i, v) in rotation.iter_mut().enumerate() {
        *v = g.float(at + 24 + (i as u64) * 4)?;
    }
    Some(Slot {
        name: g.text(at)?,
        position,
        rotation,
    })
}

fn read_preset_action(g: &Graph<'_>, id: u64, budget: &mut usize) -> Option<Preset> {
    let preset = g.obj(id + 92)?;
    let mut p = read_preset(g, preset, budget)?;
    p.groups = [100u64, 112, 124]
        .iter()
        .filter_map(|o| g.text(id + o))
        .filter(|s| !s.is_empty())
        .collect();
    Some(p)
}

fn read_preset(g: &Graph<'_>, id: u64, budget: &mut usize) -> Option<Preset> {
    *budget = budget.saturating_sub(1);
    if g.struct_name(id) != Some("GeometryPreset") {
        return None;
    }
    let mut p = Preset {
        name: g.name(id).unwrap_or_default().to_owned(),
        ..Preset::default()
    };
    if let Some(short) = p.name.rsplit('/').next() {
        p.name = short.trim_end_matches(".(GeometryPreset).xdb").to_owned();
    }
    let Some((base, bytes)) = g.array(id + 20) else {
        return Some(p);
    };
    for i in 0..(bytes / 48).min(*budget as u64) {
        let e = base + i * 48;
        let mut entry = PresetEntry {
            element: g.text(e + 36).unwrap_or_default(),
            diffuse: g.obj_name(e).map(str::to_owned),
            params: PresetParams::default(),
        };
        if let Some(params) = g.obj(e + 12) {
            entry.params = read_params(g, params);
        }
        p.entries.push(entry);
    }
    Some(p)
}

/// Texture names of a material record (`SoloShipsCommonMaterialParams` or `CommonMaterialParams`).
fn read_params(g: &Graph<'_>, id: u64) -> PresetParams {
    let mut out = PresetParams::default();
    let Some(kind) = g.struct_name(id) else {
        return out;
    };
    let Ok(m) = parse_material_params_cp(g.data_block(), g.fixes(), id, kind) else {
        return out;
    };
    let name = |v: Option<u32>| v.and_then(|v| g.name(u64::from(v))).map(str::to_owned);
    out.bump = name(m.bump_texture);
    out.effect_mask = name(m.effect_mask_texture);
    out.env_reflection = name(m.env_reflection_texture);
    out.env_specular = name(m.env_specular_texture);
    out.damage = name(m.damage_texture);
    out.damage_mask = name(m.damage_mask_texture);
    out.color_mask = name(m.color_mask_texture);
    out
}

fn push_sound(
    g: &Graph<'_>,
    actions: &mut Actions,
    event: &str,
    project: u64,
    slot: Option<String>,
    action: &str,
) {
    let (project_file, banks) = read_fmod_project(g, project);
    let pname = g.name(project).unwrap_or_default().to_owned();
    if let Some(s) = actions
        .sounds
        .iter_mut()
        .find(|s| s.event == event && s.project == pname && s.slot == slot)
    {
        if !s.actions.iter().any(|a| a == action) {
            s.actions.push(action.to_owned());
        }
        return;
    }
    actions.sounds.push(Sound {
        event: event.to_owned(),
        project: pname,
        project_file,
        banks,
        slot,
        actions: vec![action.to_owned()],
    });
}

fn read_fmod_project(g: &Graph<'_>, id: u64) -> (Option<String>, Vec<String>) {
    let mut banks = Vec::new();
    if let Some((base, bytes)) = g.array(id + 20) {
        for i in 0..(bytes / 20).min(4096) {
            if let Some(b) = g.text(base + i * 20) {
                banks.push(b);
            }
        }
    }
    (g.text(id + 36), banks)
}

/// Walks action trees: collects the effects, sounds and clips they reach.
fn collect(g: &Graph<'_>, roots: &[u64], budget: &mut usize) -> Actions {
    let mut out = Actions::default();
    let mut seen: HashSet<u64> = HashSet::new();
    let mut stack: Vec<(u64, u32)> = roots.iter().map(|r| (*r, 0)).collect();
    while let Some((id, depth)) = stack.pop() {
        if *budget == 0 || !seen.insert(id) {
            continue;
        }
        *budget -= 1;
        let Some(kind) = g.struct_name(id).map(str::to_owned) else {
            continue;
        };
        match kind.as_str() {
            "AttachVisObjectAction" => {
                if let Some(t) = g.obj(id + 76)
                    && g.struct_name(t) == Some("VisObjectTemplate")
                {
                    out.effects.push(Effect {
                        slot: g.text(id + 32),
                        template: g.name(t).unwrap_or_default().to_owned(),
                        particle_animation: g.obj_name(t + 104).map(str::to_owned),
                        geometry: g.obj_name(t + 96).map(str::to_owned),
                        action: kind.clone(),
                    });
                }
            }
            "SoundAction" => {
                if let (Some(event), Some(p)) = (g.text(id + 28), g.obj(id + 40)) {
                    push_sound(g, &mut out, &event, p, g.text(id + 16), &kind);
                }
            }
            "Sound3DAction" | "VesselDeviceSoundAction" => {
                if let (Some(event), Some(p)) = (g.text(id + 52), g.obj(id + 64)) {
                    push_sound(g, &mut out, &event, p, g.text(id + 40), &kind);
                }
            }
            "SkeletalAnimation" => push_clip(g, &mut out.clips, id),
            "VisActionList" | "ListAction" | "DeviceVisActionList" => {
                let list_field = u64::from(kind != "ListAction") * 12 + 16;
                let inline_from = if kind == "ListAction" { 40 } else { 56 };
                if let Some((base, bytes)) = g.array(id + list_field) {
                    for t in g.objects_in(base, bytes) {
                        stack.push((t, depth + 1));
                    }
                }
                for t in g.objects_in(
                    id + inline_from,
                    g.extent(id).saturating_sub(id + inline_from),
                ) {
                    stack.push((t, depth + 1));
                }
            }
            // A script or an action without a layout of its own: follow every pointer of its
            // record.
            _ if is_action(&kind) && depth < MAX_DEPTH => {
                for t in g.objects_in(id, g.extent(id) - id) {
                    stack.push((t, depth + 1));
                }
            }
            _ => {}
        }
        if is_action(&kind) && !out.kinds.contains(&kind) {
            out.kinds.push(kind);
        }
    }
    out
}

fn is_action(kind: &str) -> bool {
    kind.ends_with("Action")
        || kind.ends_with("ActionList")
        || kind.ends_with("VisScript")
        || kind.ends_with("VisActionList")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::DbFile;
    use crate::fixes::PackFix;

    fn fix(offset: u64, tag: u8, value: u32) -> PackFix {
        PackFix { offset, tag, value }
    }

    fn put(d: &mut [u8], at: usize, v: u32) {
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// Stores `text` NUL terminated in the string pool and makes the field at `field` point
    /// at it (tag 1, byte size in the next word).
    fn string(d: &mut [u8], f: &mut Vec<PackFix>, pool: &mut usize, field: u64, text: &str) {
        let bytes = text.len() + 1;
        d[*pool..*pool + text.len()].copy_from_slice(text.as_bytes());
        d[*pool + text.len()] = 0;
        f.push(fix(field, 1, *pool as u32));
        put(d, (field + 4) as usize, bytes as u32);
        *pool += bytes + (4 - bytes % 4) % 4;
    }

    /// A tiny ship. Struct indexes: 0 VesselResource, 1 DefaultEquipment, 2 VesselItem,
    /// 3 VesselComponent, 4 VesselAttachStaticObjectAction, 5 StaticObject, 6 VisObjectTemplate,
    /// 7 Geometry, 8 SkeletalAnimation, 9 SoundAction, 10 FMODProject,
    /// 11 VesselCannonFireAction, 12 VesselComponentVisualStatesAction,
    /// 13 VesselChangeGeometryPresetAction, 14 GeometryPreset.
    fn synthetic() -> (crate::db32::Database32, Vec<u8>, Vec<PackFix>) {
        let structs: Vec<String> = [
            "VesselResource",
            "DefaultEquipment",
            "VesselItem",
            "VesselComponent",
            "VesselAttachStaticObjectAction",
            "StaticObject",
            "VisObjectTemplate",
            "Geometry",
            "SkeletalAnimation",
            "SoundAction",
            "FMODProject",
            "VesselCannonFireAction",
            "VesselComponentVisualStatesAction",
            "VesselChangeGeometryPresetAction",
            "GeometryPreset",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let mut d = vec![0u8; 8192];
        let mut f = Vec::new();
        // Object layout: ship 100, equipment 200, items array 300 (1 x 12 B), item 400,
        // components array 500 (1 x 8 B), component 600, action array 700 (3 x 4 B),
        // attach action 800, static object 900 (+108: slots array 950, one 44 B slot),
        // template 1000, geometry 1100, clip array 1200 (1 x 68 B), clip 1300, sound action
        // 1400, fire action 1600, project 1700, states action 1800 (+16: array 1900, one 16 B
        // entry), preset action 2000, preset 2400 (+20: array 2500, one 48 B entry). Strings
        // live in a pool from 4000 on.
        let mut pool = 4000usize;
        f.push(fix(100, 2, 0));
        f.push(fix(100 + 80, 0, 200));
        f.push(fix(200, 3, 1));
        f.push(fix(200 + 20, 1, 300));
        put(&mut d, 200 + 24, 12);
        f.push(fix(300, 0, 400));
        f.push(fix(400, 2, 2));
        f.push(fix(400 + 24, 1, 500));
        put(&mut d, 400 + 28, 8);
        string(&mut d, &mut f, &mut pool, 400 + 256, "vessel_hull");
        f.push(fix(500, 0, 600));
        f.push(fix(600, 3, 3));
        f.push(fix(600 + 28, 1, 700));
        put(&mut d, 600 + 32, 12);
        f.push(fix(700, 0, 800));
        f.push(fix(700 + 4, 0, 1600));
        f.push(fix(700 + 8, 0, 1800));
        f.push(fix(800, 3, 4));
        string(&mut d, &mut f, &mut pool, 800 + 44, "Slot_Board");
        f.push(fix(800 + 56, 0, 900));
        f.push(fix(900, 2, 5));
        f.push(fix(900 + 28, 0, 1000));
        f.push(fix(900 + 108, 1, 950));
        put(&mut d, 900 + 112, SLOT_SIZE as u32);
        string(&mut d, &mut f, &mut pool, 950, "CannonMuzzle");
        for (i, v) in [1f32, 2.0, 3.0].iter().enumerate() {
            put(&mut d, 950 + 12 + i * 4, v.to_bits());
        }
        for (i, v) in [0.25f32, 0.5, 0.75, 1.0].iter().enumerate() {
            put(&mut d, 950 + 24 + i * 4, v.to_bits());
        }
        f.push(fix(1000, 2, 6));
        f.push(fix(1000 + 96, 0, 1100));
        f.push(fix(1000 + 156, 1, 1200));
        put(&mut d, 1000 + 160, CLIP_SIZE as u32);
        f.push(fix(1200 + 56, 0, 1300));
        f.push(fix(1300, 2, 8));
        string(&mut d, &mut f, &mut pool, 1300 + 136, "idle");
        f.push(fix(1400, 3, 9));
        string(&mut d, &mut f, &mut pool, 1400 + 16, "CannonMuzzle");
        string(&mut d, &mut f, &mut pool, 1400 + 28, "Cannons/Small");
        f.push(fix(1400 + 40, 0, 1700));
        f.push(fix(1600, 3, 11));
        f.push(fix(1600 + 48, 0, 1400));
        f.push(fix(1700, 3, 10));
        string(&mut d, &mut f, &mut pool, 1700 + 36, "a/bev.bev");
        f.push(fix(1700 + 20, 1, 1750));
        put(&mut d, 1700 + 24, 20);
        string(&mut d, &mut f, &mut pool, 1750, "Solo/SFX/ASS.bsb");
        // Visual states: the state names its preset.
        f.push(fix(1800, 3, 12));
        f.push(fix(1800 + 16, 1, 1900));
        put(&mut d, 1800 + 20, 16);
        string(&mut d, &mut f, &mut pool, 1900, "Color_01");
        f.push(fix(1900 + 12, 0, 2000));
        f.push(fix(2000, 3, 13));
        f.push(fix(2000 + 92, 0, 2400));
        string(&mut d, &mut f, &mut pool, 2000 + 100, "Items");
        f.push(fix(2400, 3, 14));
        f.push(fix(2400 + 20, 1, 2500));
        put(&mut d, 2400 + 24, 48);
        f.push(fix(2500, 0, 2700));
        string(&mut d, &mut f, &mut pool, 2500 + 36, "Board");
        let names = [
            (100u64, "Ships/Ship1.(VesselResource).xdb"),
            (400, "Ships/Ship1/Hull/V_1_1.(VesselItem).xdb"),
            (600, "Parts/Board.(VesselComponent).xdb"),
            (900, "Parts/Board.(StaticObject).xdb"),
            (1000, "Parts/Board.(VisObjectTemplate).xdb"),
            (1100, "Parts/Board.(Geometry).xdb"),
            (1300, "Parts/Board.(SkeletalAnimation).xdb"),
            (1700, "SFX/ASS.(FMODProject).xdb"),
            (2400, "Solo/Vessels/Presets/Color_01.(GeometryPreset).xdb"),
            (2700, "Parts/Board_01.(Texture).xdb"),
        ];
        let files: Vec<DbFile> = names
            .iter()
            .map(|(id, n)| DbFile {
                name: (*n).to_owned(),
                db_id: *id,
            })
            .collect();
        let db = crate::db32::Database32 {
            structs,
            files,
            data: 0..8192,
            is_7_0: false,
        };
        (db, d, f)
    }

    fn graph() -> (crate::db32::Database32, Vec<u8>, Vec<PackFix>) {
        synthetic()
    }

    #[test]
    fn reads_the_ship_tree() {
        let (db, d, f) = graph();
        let g = Graph::new(&db, &d, &f, &crate::Limits::default()).unwrap();
        let ship = read_ship(&g, "ships/ship1.(vesselresource).xdb").unwrap();
        assert_eq!(ship.vessel, "Ships/Ship1.(VesselResource).xdb");
        assert_eq!(ship.equipment.len(), 1);
        let item = &ship.equipment[0];
        assert_eq!(item.class.as_deref(), Some("vessel_hull"));
        assert_eq!(item.components.len(), 1);
        let c = &item.components[0];
        assert_eq!(c.name, "Parts/Board.(VesselComponent).xdb");
        let attach = c.attach.as_ref().expect("attach");
        assert_eq!(attach.slot.as_deref(), Some("Slot_Board"));
        assert_eq!(attach.model.geometry, "Parts/Board.(Geometry).xdb");
        // The slot: position at +12, quaternion at +24.
        assert_eq!(attach.model.slots.len(), 1);
        let slot = &attach.model.slots[0];
        assert_eq!(slot.name, "CannonMuzzle");
        assert_eq!(slot.position, [1.0, 2.0, 3.0]);
        assert_eq!(slot.rotation, [0.25, 0.5, 0.75, 1.0]);
        assert_eq!(attach.model.clips.len(), 1);
        assert_eq!(attach.model.clips[0].name, "idle");
        // The visual state names its preset, the preset its element and texture.
        assert_eq!(c.states.len(), 1);
        assert_eq!(c.states[0].name, "Color_01");
        let preset = c.states[0].preset.as_ref().expect("preset");
        assert_eq!(preset.name, "Color_01");
        assert_eq!(preset.groups, vec!["Items".to_owned()]);
        assert_eq!(preset.entries.len(), 1);
        assert_eq!(preset.entries[0].element, "Board");
        assert_eq!(
            preset.entries[0].diffuse.as_deref(),
            Some("Parts/Board_01.(Texture).xdb")
        );
        assert_eq!(c.actions.sounds.len(), 1);
        assert_eq!(c.actions.sounds[0].event, "Cannons/Small");
        assert_eq!(c.actions.sounds[0].slot.as_deref(), Some("CannonMuzzle"));
        assert_eq!(c.actions.sounds[0].project, "SFX/ASS.(FMODProject).xdb");
        assert_eq!(
            c.actions.sounds[0].project_file.as_deref(),
            Some("a/bev.bev")
        );
        assert_eq!(
            c.actions.sounds[0].banks,
            vec!["Solo/SFX/ASS.bsb".to_owned()]
        );
        assert_eq!(c.actions.sounds[0].actions, vec!["SoundAction".to_owned()]);
        assert_eq!(
            c.actions.kinds,
            vec![
                "VesselAttachStaticObjectAction".to_owned(),
                "VesselCannonFireAction".to_owned(),
                "VesselComponentVisualStatesAction".to_owned(),
                "SoundAction".to_owned()
            ]
        );
    }

    #[test]
    fn unknown_ship_or_another_record_is_an_error() {
        let (db, d, f) = graph();
        let g = Graph::new(&db, &d, &f, &crate::Limits::default()).unwrap();
        assert!(read_ship(&g, "nope").is_err());
        // A record that is not a VesselResource.
        assert!(read_ship(&g, "parts/board.(staticobject).xdb").is_err());
        // A name part is enough.
        assert_eq!(read_ship(&g, "ship1").unwrap().equipment.len(), 1);
        // Without the pointer to the component the item has no parts.
        let f2: Vec<PackFix> = f.iter().copied().filter(|x| x.offset != 500).collect();
        let g2 = Graph::new(&db, &d, &f2, &crate::Limits::default()).unwrap();
        assert!(
            read_ship(&g2, "ship1").unwrap().equipment[0]
                .components
                .is_empty()
        );
    }

    #[test]
    fn truncated_images_never_panic() {
        let (db, d, f) = graph();
        for cut in 0..d.len() {
            let Ok(g) = Graph::new(&db, &d[..cut], &f, &crate::Limits::default()) else {
                continue;
            };
            let _ = read_ship(&g, "ship1");
        }
    }
}
