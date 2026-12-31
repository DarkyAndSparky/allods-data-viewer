//! A ship of Cloud Pirates as files for Blender: `adv vessel <name> --export DIR`.
//!
//! One glTF binary holds the hull and every part. A part hangs under the bone or the mount point
//! of the model it attaches to, as the database names it; the clips are merged by kind (every
//! `idle` of every part is one animation). `manifest.json` lists what was placed how, the paint
//! jobs, the sounds with the waves they play and the effects; `sounds/` holds the waves as WAV,
//! `fx/` the sampled particle tracks as JSON; `import_ship.py` brings it all into Blender.

use std::collections::{BTreeMap, HashMap};

use adv_core::fev1::PlaylistEntry;
use adv_core::geometry::MeshPart;
use adv_core::scene::{AddedModel, ModelInput, Node, Scene};
use adv_core::vessel::{Effect, PresetEntry, Sound};
use serde_json::{Value, json};

use crate::{MAX_TEXTURE_PNG, Options, Preview, Session, SessionError, collect_all_paks};

/// The clips of every kind with the bones of the model each one plays on.
type ClipSources = BTreeMap<String, Vec<(adv_core::animation::Clip, HashMap<String, Node>)>>;

/// The Blender script written next to the manifest.
pub const IMPORT_SCRIPT: &str = include_str!("import_ship.py");

/// What a ship export holds, before it is written.
#[derive(Debug)]
pub struct ShipExport {
    /// Stem of the vessel resource (`Ship6`).
    pub name: String,
    /// The composite scene.
    pub glb: Vec<u8>,
    /// `manifest.json`.
    pub manifest: String,
    /// Waves as `(file name inside sounds/, bytes)`.
    pub sounds: Vec<(String, Vec<u8>)>,
    /// Sampled effects as `(file name inside fx/, JSON)`.
    pub effects: Vec<(String, String)>,
    /// What could not be resolved, in plain words.
    pub notes: Vec<String>,
    /// Parts placed in the scene.
    pub parts: usize,
    /// Animations of the scene (clips merged by kind).
    pub animations: usize,
}

/// The file of a database resource: the name with `.xdb` replaced by `.bin`.
#[must_use]
pub fn file_of(resource: &str) -> String {
    if resource.ends_with(".bin") {
        return resource.to_owned();
    }
    format!("{}.bin", resource.strip_suffix(".xdb").unwrap_or(resource))
}

/// The last path element of a name, without a type suffix (`Ship6` of `…/Ship6.(VesselResource).xdb`).
fn stem(name: &str) -> &str {
    let last = name.rsplit('/').next().unwrap_or(name);
    last.split_once(".(").map_or(last, |(s, _)| s)
}

/// A file name without path separators or characters a shell quotes.
fn safe(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => c,
            _ => '_',
        })
        .collect()
}

struct Placed {
    component: String,
    added: AddedModel,
    slots: Vec<(String, [f32; 3], [f32; 4])>,
}

impl Session {
    /// The path of the entry `inner` (any case) in the archive that holds it, as
    /// `data/Packs/X.pak/inner`; `None` when no archive of the folder has it.
    #[must_use]
    pub fn locate(&self, inner: &str) -> Option<String> {
        let index = self.entry_index.get_or_init(|| {
            let mut files = Vec::new();
            match &self.only {
                Some(name) => files.push(self.root.join(name)),
                None => collect_all_paks(&self.root, 0, &mut files),
            }
            files.sort();
            let mut map: HashMap<String, String> = HashMap::new();
            for file in files {
                let Some(rel) = file.strip_prefix(&self.root).ok().map(|p| {
                    p.to_string_lossy()
                        .chars()
                        .map(|c| if c == '\\' { '/' } else { c })
                        .collect::<String>()
                }) else {
                    continue;
                };
                let _ = self.with_pak(&file, |o| {
                    for e in o.pak.entries() {
                        let path = e.path.as_str();
                        map.entry(path.to_ascii_lowercase())
                            .or_insert_with(|| format!("{rel}/{path}"));
                    }
                    Ok(())
                });
            }
            map
        });
        index.get(&inner.to_ascii_lowercase()).cloned()
    }

    /// The file of a database resource, in the archive that holds it.
    fn path_of(&self, resource: &str) -> String {
        let file = file_of(resource);
        self.locate(&file).unwrap_or(file)
    }

    /// An archive path as the session reads it: with the archive in front when a bare path.
    fn archive_path(&self, path: &str) -> String {
        self.locate(path).unwrap_or_else(|| path.to_owned())
    }

    /// The ship `vessel` as one glTF scene with its manifest, waves and effects.
    ///
    /// `paint` names a visual state (`Color_02`); the parts that have it use the textures of
    /// its preset, the others keep their own.
    ///
    /// # Errors
    ///
    /// Fails when the vessel or its geometries cannot be read, or when it has no geometry.
    pub fn ship_export(
        &self,
        vessel: &str,
        paint: Option<&str>,
    ) -> Result<ShipExport, SessionError> {
        self.ship_assemble(vessel, None, paint)
    }

    /// Like [`Session::ship_export`] with a choice of equipment: with `items` only the equipment
    /// items of those names are assembled (the others, say another hull variant, stay out).
    ///
    /// # Errors
    ///
    /// Fails like [`Session::ship_export`], and when a name in `items` is not an item of the ship.
    pub fn ship_assemble(
        &self,
        vessel: &str,
        items: Option<&[String]>,
        paint: Option<&str>,
    ) -> Result<ShipExport, SessionError> {
        let mut ship = self.ship(vessel)?;
        if let Some(items) = items {
            if let Some(bad) = items
                .iter()
                .find(|n| !ship.equipment.iter().any(|i| &i.name == *n))
            {
                return Err(SessionError::Failed(format!(
                    "{}: no equipment item {bad}",
                    ship.vessel
                )));
            }
            ship.equipment.retain(|i| items.contains(&i.name));
        }
        let mut scene = Scene::new();
        let mut textures: HashMap<String, Option<Vec<u8>>> = HashMap::new();
        let mut placed: Vec<Placed> = Vec::new();
        let mut roots: Vec<Node> = Vec::new();
        let mut clips: ClipSources = BTreeMap::new();
        let mut parts_json: Vec<Value> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let mut fps: u32 = 30;
        if let Some(p) = paint
            && !ship
                .equipment
                .iter()
                .flat_map(|i| i.components.iter())
                .any(|c| c.states.iter().any(|s| s.name == p))
        {
            notes.push(format!(
                "no part has the visual state {p}; the parts keep their own textures"
            ));
        }
        type Work<'a> = (
            &'a adv_core::vessel::Item,
            &'a adv_core::vessel::Component,
            &'a adv_core::vessel::Attach,
        );
        let mut work: Vec<Work<'_>> = Vec::new();
        for item in &ship.equipment {
            for c in &item.components {
                for a in c.attach.iter().chain(c.also.iter()) {
                    work.push((item, c, a));
                }
            }
        }
        // The parts attached to the root go first: the slot rig of the ship (`Ship_grand`, a
        // model of four vertices whose bones are the slots) is one of them, and the slots the
        // other parts name are its bones. A part whose slot is not placed yet waits a round.
        work.sort_by_key(|(_, _, a)| a.slot.is_some());
        let mut last_round = false;
        loop {
            let before = placed.len();
            let mut rest = Vec::new();
            for (item, c, attach) in work.drain(..) {
                let geometry = self.path_of(&attach.model.geometry);
                let slot = attach.slot.as_deref();
                let found = slot.and_then(|s| self.mount_point(s, &placed, &mut scene));
                if slot.is_some() && found.is_none() && !last_round {
                    rest.push((item, c, attach));
                    continue;
                }
                let (mesh_parts, textures_json) =
                    self.mesh_parts_of(&geometry, paint, c, &mut textures, &mut notes)?;
                let g = self.geometry_of(&geometry)?;
                let (parent, placement) = match (slot, found) {
                    (None, _) => (None, "root".to_owned()),
                    (Some(_), Some(f)) => f,
                    (Some(s), None) => {
                        notes.push(format!(
                            "{}: slot {s} is in no placed model; the part sits at the origin",
                            c.name
                        ));
                        (roots.first().copied(), "origin (slot not found)".to_owned())
                    }
                };
                // A weapon attached to the root is one model the game shows on every mount
                // point of its kind; so it is added once per point.
                let instances: Vec<(Option<Node>, String)> = match (&parent, &item.class) {
                    (None, Some(class)) if class.starts_with("vessel_weapon_") => {
                        let mounts = cannon_mounts(class, &placed);
                        if mounts.is_empty() {
                            vec![(parent, placement)]
                        } else {
                            notes.push(format!(
                                "{}: one instance per mount point of the hull ({class}): a rule, the database names the points only by the class",
                                c.name
                            ));
                            mounts
                        }
                    }
                    _ => vec![(parent, placement)],
                };
                // Effects (flames, glows) are marked in the name: a viewer draws them with
                // additive light instead of as solid models.
                let node_name = if attach.model.geometry.contains("/FX/") {
                    format!("fx:{}", stem(&attach.model.geometry))
                } else {
                    stem(&attach.model.geometry).to_owned()
                };
                let mut instance_json = Vec::new();
                let mut first: Option<AddedModel> = None;
                for (parent, placement) in instances {
                    let added = scene
                        .add_model(&ModelInput {
                            name: &node_name,
                            geometry: &g,
                            parts: &mesh_parts,
                            parent,
                            translation: [0.0; 3],
                            rotation: [0.0, 0.0, 0.0, 1.0],
                        })
                        .map_err(|e| {
                            SessionError::Failed(format!("{}: {e}", attach.model.geometry))
                        })?;
                    if parent.is_none() {
                        roots.push(added.group);
                    }
                    instance_json.push(json!({"parent": placement, "node": added.group}));
                    if first.is_none() {
                        for clip in &attach.model.clips {
                            let file = self.path_of(&clip.resource);
                            let data = self.read(&file)?;
                            let decoded = self.decode_clip(&data, &file)?;
                            fps = u32::from(decoded.fps).max(1);
                            clips
                                .entry(clip.name.clone())
                                .or_default()
                                .push((decoded, added.bones.clone()));
                        }
                        first = Some(added);
                    }
                }
                let Some(added) = first else {
                    return Err(SessionError::Failed(format!("{}: no instance", c.name)));
                };
                parts_json.push(json!({
                    "item": item.name,
                    "class": item.class,
                    "component": c.name,
                    "geometry": attach.model.geometry,
                    "attachedBy": attach.action,
                    "slot": attach.slot,
                    "instances": instance_json,
                    "bones": added.bones.keys().collect::<Vec<_>>(),
                    "textures": textures_json,
                    "clips": attach.model.clips.iter().map(|k| json!({"name": k.name, "resource": k.resource})).collect::<Vec<_>>(),
                    "mountPoints": attach.model.slots.iter().map(|s| json!({"name": s.name, "position": s.position, "rotation": s.rotation})).collect::<Vec<_>>(),
                    "visualStates": c.states.iter().map(state_json).collect::<Vec<_>>(),
                }));
                placed.push(Placed {
                    component: c.name.clone(),
                    added,
                    slots: attach
                        .model
                        .slots
                        .iter()
                        .map(|s| (s.name.clone(), s.position, s.rotation))
                        .collect(),
                });
            }
            if rest.is_empty() {
                break;
            }
            if placed.len() == before {
                last_round = true;
            }
            work = rest;
        }
        if placed.is_empty() {
            return Err(SessionError::Failed(format!(
                "{}: the vessel has no geometry",
                ship.vessel
            )));
        }
        let mut animations: Vec<Value> = Vec::new();
        for (kind, sources) in &clips {
            let usable: Vec<(&adv_core::animation::Clip, &HashMap<String, Node>)> = sources
                .iter()
                .filter(|(c, bones)| c.names.iter().any(|n| bones.contains_key(n)))
                .map(|(c, bones)| (c, bones))
                .collect();
            if usable.is_empty() {
                notes.push(format!("clip {kind}: no track meets a bone of its model"));
                continue;
            }
            scene
                .add_clip(kind, &usable)
                .map_err(|e| SessionError::Failed(format!("clip {kind}: {e}")))?;
            let frames = usable
                .iter()
                .map(|(c, _)| u32::from(c.frames))
                .max()
                .unwrap_or(0);
            animations.push(json!({
                "name": kind,
                "frames": frames,
                "models": usable.iter().map(|(_, b)| b.len()).sum::<usize>(),
            }));
        }
        let glb = scene
            .finish(&roots)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", ship.vessel)))?;
        let mut sounds_json: Vec<Value> = Vec::new();
        let mut waves: Vec<(String, Vec<u8>)> = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();
        let sound_list: Vec<&Sound> = ship
            .equipment
            .iter()
            .flat_map(|i| i.components.iter())
            .flat_map(|c| c.actions.sounds.iter())
            .chain(ship.own.sounds.iter())
            .collect();
        for s in &sound_list {
            let entry = self.sound_json(s, &mut waves, &mut seen, &mut notes);
            sounds_json.push(entry);
        }
        let effect_list: Vec<&Effect> = ship
            .equipment
            .iter()
            .flat_map(|i| i.components.iter())
            .flat_map(|c| c.actions.effects.iter())
            .chain(ship.own.effects.iter())
            .collect();
        let mut effects: Vec<(String, String)> = Vec::new();
        let mut done: Vec<String> = Vec::new();
        for e in &effect_list {
            let Some(animation) = &e.particle_animation else {
                continue;
            };
            if done.iter().any(|d| d == animation) {
                continue;
            }
            done.push(animation.clone());
            let file = self.path_of(animation);
            match self.effect_json(&file) {
                Ok(doc) => {
                    let name = format!("{}.json", safe(stem(animation)));
                    effects.push((name, doc));
                }
                Err(e) => notes.push(format!("{file}: {e}")),
            }
        }
        let markers: Vec<Value> = sound_list
            .iter()
            .filter(|s| s.actions.iter().any(|a| a.contains("Fire")))
            .map(|s| json!({"frame": 1, "name": format!("fire {}", s.event)}))
            .collect();
        let manifest = serde_json::to_string_pretty(&json!({
            "schema": 1,
            "vessel": stem(&ship.vessel),
            "resource": ship.vessel,
            "glb": format!("{}.glb", stem(&ship.vessel)),
            "paint": paint,
            "fps": fps,
            "parts": parts_json,
            "animations": animations,
            "sounds": sounds_json,
            "effects": effect_list.iter().map(|e| json!({
                "slot": e.slot, "template": e.template, "particleAnimation": e.particle_animation,
                "geometry": e.geometry, "action": e.action,
                "file": e.particle_animation.as_deref().map(|a| format!("{}.json", safe(stem(a)))),
            })).collect::<Vec<_>>(),
            "markers": markers,
            "notes": notes,
        }))
        .map_err(|e| SessionError::Failed(format!("manifest: {e}")))?;
        Ok(ShipExport {
            name: stem(&ship.vessel).to_owned(),
            glb,
            manifest,
            sounds: waves,
            effects,
            notes,
            parts: parts_json.len(),
            animations: animations.len(),
        })
    }

    /// The mesh parts of a geometry with their textures; a visual state's preset replaces the
    /// diffuse texture of the elements it paints.
    fn mesh_parts_of(
        &self,
        geometry: &str,
        paint: Option<&str>,
        c: &adv_core::vessel::Component,
        textures: &mut HashMap<String, Option<Vec<u8>>>,
        notes: &mut Vec<String>,
    ) -> Result<(Vec<MeshPart>, Vec<Value>), SessionError> {
        let (elements, prefix) = self.bindings_of(geometry)?;
        let info = self.model_parts(geometry).unwrap_or_default();
        let painted: HashMap<&str, &PresetEntry> = paint
            .and_then(|p| c.states.iter().find(|s| s.name == p))
            .and_then(|s| s.preset.as_ref())
            .map(|p| p.entries.iter().map(|e| (e.element.as_str(), e)).collect())
            .unwrap_or_default();
        let mut parts = Vec::new();
        let mut used = Vec::new();
        for (index, e) in elements.iter().enumerate() {
            let from_state = painted
                .get(e.name.as_str())
                .and_then(|p| p.diffuse.as_deref());
            let own = e
                .diffuse
                .as_deref()
                .or_else(|| info.get(index).and_then(|p| p.texture.as_deref()));
            let path = match from_state.or(own) {
                Some(name) => match name.strip_suffix(".(texture).xdb") {
                    Some(s) => Some(self.texture_vpath(&prefix, s)),
                    None => Some(name.to_owned()),
                },
                None => None,
            };
            let png = path.as_deref().and_then(|p| {
                textures
                    .entry(p.to_owned())
                    .or_insert_with(|| match self.preview_with(p, Options::default(), false) {
                        Ok(Preview::Image { png, .. }) if png.len() <= MAX_TEXTURE_PNG => Some(png),
                        _ => {
                            notes.push(format!("{p}: no picture"));
                            None
                        }
                    })
                    .clone()
            });
            if path.is_some() && png.is_none() {
                notes.push(format!("{geometry}: texture of {} not decoded", e.name));
            }
            used.push(json!({
                "element": e.name,
                "texture": path,
                "painted": from_state.is_some(),
            }));
            parts.push(MeshPart {
                index_begin: e.index_begin,
                index_end: e.index_end,
                png,
                fx_png: None,
            });
        }
        Ok((parts, used))
    }

    fn geometry_of(&self, vpath: &str) -> Result<adv_core::geometry::Geometry, SessionError> {
        let data = self.read(vpath)?;
        let inflated = adv_core::geometry::inflate(&data, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
        adv_core::geometry::parse(&inflated, None)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    fn decode_clip(
        &self,
        data: &[u8],
        file: &str,
    ) -> Result<adv_core::animation::Clip, SessionError> {
        let inflated = adv_core::geometry::inflate(data, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{file}: {e}")))?;
        adv_core::animation::decode(&inflated)
            .map_err(|e| SessionError::Failed(format!("{file}: {e}")))
    }

    /// Where a part with the slot `slot` hangs: the bone of that name in a placed model, else an
    /// empty node at the mount point of that name of a placed model; `None` when neither exists.
    fn mount_point(
        &self,
        slot: &str,
        placed: &[Placed],
        scene: &mut Scene,
    ) -> Option<(Option<Node>, String)> {
        for p in placed {
            if let Some(node) = p.added.bones.get(slot) {
                return Some((Some(*node), format!("bone {slot} of {}", p.component)));
            }
        }
        for p in placed {
            if let Some((name, position, rotation)) = p.slots.iter().find(|s| s.0 == slot) {
                let node = scene
                    .empty(name, Some(p.added.group), *position, *rotation)
                    .ok()?;
                return Some((Some(node), format!("mount point {slot} of {}", p.component)));
            }
        }
        None
    }

    /// The manifest entry of a sound with the waves its definitions play, as WAV in `waves`.
    fn sound_json(
        &self,
        s: &Sound,
        waves: &mut Vec<(String, Vec<u8>)>,
        seen: &mut HashMap<String, usize>,
        notes: &mut Vec<String>,
    ) -> Value {
        let mut definitions: Vec<Value> = Vec::new();
        let mut frame = 1u32;
        if let Some(project) = &s.project_file {
            match self.read(&self.archive_path(project)).and_then(|d| {
                adv_core::bev::parse(&d, &self.limits)
                    .map_err(|e| SessionError::Failed(e.to_string()))
            }) {
                Ok(bev) => {
                    for (def, distance) in bev.definitions_for(&s.event) {
                        let mut list = Vec::new();
                        for entry in &def.entries {
                            let PlaylistEntry::Wave(w) = entry else {
                                continue;
                            };
                            let key = format!("{}#{}", w.bank, w.index);
                            let file = match seen.get(&key) {
                                Some(i) => format!("{}.wav", safe(&waves[*i].0)),
                                None => match self.wave_of(
                                    s,
                                    &w.bank,
                                    w.index as usize,
                                    w.file.trim_end_matches(".wav"),
                                ) {
                                    Some((name, bytes)) => {
                                        let file = format!("{name}.wav");
                                        seen.insert(key, waves.len());
                                        waves.push((file.clone(), bytes));
                                        file
                                    }
                                    None => {
                                        notes.push(format!(
                                            "{}: wave {} ({}, index {}) not decoded",
                                            s.event, w.file, w.bank, w.index
                                        ));
                                        continue;
                                    }
                                },
                            };
                            list.push(json!({"file": w.file, "bank": w.bank, "index": w.index, "lengthMs": w.length, "wav": file}));
                        }
                        definitions
                            .push(json!({"name": def.name, "distance": distance, "waves": list}));
                    }
                    if definitions.is_empty() {
                        notes.push(format!("{}: no definition matches in {project}", s.event));
                    }
                }
                Err(e) => notes.push(format!("{project}: {e}")),
            }
        }
        if s.actions.iter().any(|a| a.contains("Fire")) {
            frame = 1;
        }
        json!({
            "event": s.event,
            "project": s.project,
            "bev": s.project_file,
            "banks": s.banks,
            "slot": s.slot,
            "actions": s.actions,
            "frame": frame,
            "definitions": definitions,
        })
    }

    /// Stream `index` of the bank named `bank` (the `.bsb` of the sound's project) as WAV.
    fn wave_of(
        &self,
        s: &Sound,
        bank: &str,
        index: usize,
        wave: &str,
    ) -> Option<(String, Vec<u8>)> {
        let rank = |b: &String| {
            let stem = b.rsplit('/').next().unwrap_or(b);
            usize::from(
                !stem
                    .rsplit_once('.')
                    .is_some_and(|(n, _)| n.eq_ignore_ascii_case(bank)),
            )
        };
        let mut banks: Vec<&String> = s.banks.iter().collect();
        banks.sort_by_key(|b| rank(b));
        for b in banks {
            if let Ok(bytes) = self.audio_wav(&self.archive_path(b), index) {
                return Some((safe(wave), bytes));
            }
        }
        None
    }

    /// A `.(ParticleAnimation).bin` sampled per frame.
    fn effect_json(&self, vpath: &str) -> Result<String, SessionError> {
        let data = self.read(vpath)?;
        let data = adv_core::geometry::inflate(&data, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
        let word = |at: usize| -> Option<u32> {
            data.get(at..at + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let mut at = 0usize;
        let mut body = None;
        while at + 8 <= data.len() {
            let (Some(id), Some(size)) = (word(at), word(at + 4)) else {
                break;
            };
            let size = size as usize;
            if id == 0 {
                body = data.get(at + 8..at + 8 + size);
                break;
            }
            at += 8 + size;
        }
        let sets = adv_core::particles::ParticleSets::parse(
            body.ok_or_else(|| SessionError::Failed(format!("{vpath}: no chunk 0 (particles)")))?,
        )
        .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
        let mut frames = Vec::new();
        for f in 0..=sets.duration() {
            let particles: Vec<Value> = sets
                .alive(f)
                .iter()
                .map(|(e, _, p)| {
                    json!([
                        e,
                        p.position[0],
                        p.position[1],
                        p.position[2],
                        p.size[0],
                        p.size[1],
                        p.rotation,
                        p.color[0],
                        p.color[1],
                        p.color[2],
                        p.color[3],
                        p.sprite
                    ])
                })
                .collect();
            frames.push(json!({"frame": f, "particles": particles}));
        }
        serde_json::to_string(&json!({
            "schema": 1,
            "animation": vpath,
            "sprites": sets.sprites,
            "emitters": sets.emitters.len(),
            "particle": ["emitter", "x", "y", "z", "width", "height", "rotation", "r", "g", "b", "a", "sprite"],
            "frames": frames,
        }))
        .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }
}

/// The bones of the placed models a weapon of the item class `class` is mounted on: the
/// boards on the left and right rows, the forward weapons on the bow points, any other kind on
/// the points named `Cannon<kind>`.
fn cannon_mounts(class: &str, placed: &[Placed]) -> Vec<(Option<Node>, String)> {
    let kind = class.trim_start_matches("vessel_weapon_");
    let mut out = Vec::new();
    for p in placed {
        for (name, node) in &p.added.bones {
            if !name.starts_with("Cannon") {
                continue;
            }
            let ok = match kind {
                "boards" => {
                    (name.starts_with("CannonLeft") || name.starts_with("CannonRight"))
                        && !name.contains("Forward")
                        && !name.contains("Up")
                }
                "forward" => name.contains("Forward"),
                other => name
                    .to_ascii_lowercase()
                    .contains(&format!("cannon{other}")),
            };
            if ok {
                out.push((Some(*node), format!("bone {name} of {}", p.component)));
            }
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

fn state_json(s: &adv_core::vessel::State) -> Value {
    json!({
        "name": s.name,
        "preset": s.preset.as_ref().map(|p| json!({
            "name": p.name,
            "groups": p.groups,
            "elements": p.entries.iter().map(|e| json!({"element": e.element, "diffuse": e.diffuse})).collect::<Vec<_>>(),
        })),
    })
}

/// Writes the export into `dir` (`<name>.glb`, `manifest.json`, `import_ship.py`, `sounds/`,
/// `fx/`); the names of the files written. Existing files are an error unless `overwrite`.
///
/// # Errors
///
/// Fails when a file cannot be written or exists already.
pub fn write_ship_export(
    dir: &std::path::Path,
    export: &ShipExport,
    overwrite: bool,
) -> Result<Vec<String>, SessionError> {
    let mut written = Vec::new();
    let mut put = |rel: String, bytes: &[u8]| -> Result<(), SessionError> {
        let path = dir.join(&rel);
        if !overwrite && path.exists() {
            return Err(SessionError::Failed(format!(
                "{}: exists (use --overwrite)",
                path.display()
            )));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| SessionError::Failed(format!("{}: {e}", parent.display())))?;
        }
        std::fs::write(&path, bytes)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", path.display())))?;
        written.push(rel);
        Ok(())
    };
    put(format!("{}.glb", export.name), &export.glb)?;
    put("manifest.json".to_owned(), export.manifest.as_bytes())?;
    put("import_ship.py".to_owned(), IMPORT_SCRIPT.as_bytes())?;
    for (name, bytes) in &export.sounds {
        put(format!("sounds/{name}"), bytes)?;
    }
    for (name, text) in &export.effects {
        put(format!("fx/{name}"), text.as_bytes())?;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_names_become_files_and_stems() {
        assert_eq!(file_of("A/B.(Geometry).xdb"), "A/B.(Geometry).bin");
        assert_eq!(file_of("A/B.bin"), "A/B.bin");
        assert_eq!(stem("Solo/Ship6.(VesselResource).xdb"), "Ship6");
        assert_eq!(stem("Board"), "Board");
        assert_eq!(safe("ASS/Move: Sails"), "ASS_Move__Sails");
    }

    #[test]
    fn the_blender_script_is_shipped() {
        assert!(IMPORT_SCRIPT.contains("import_ship.py"));
        assert!(IMPORT_SCRIPT.contains("manifest.json"));
    }
}
