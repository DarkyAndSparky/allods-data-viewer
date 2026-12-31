//! Ships of Cloud Pirates: the object graph of the client database and what a ship is made of.
//! Shown by `adv vessel`.

use std::sync::Arc;

use adv_core::db32::Database32;
use adv_core::fixes::PackFix;
use adv_core::vessel::{Actions, Ship};

use crate::{Session, SessionError};

/// The 32-bit resource database of the client with its pointer-fix table.
pub struct ObjectDb {
    /// Inflated `Bin/pack.bin`.
    pub payload: Vec<u8>,
    /// Names, struct table and the data block range.
    pub db: Database32,
    /// Every pointer fix of the database.
    pub fixes: Vec<PackFix>,
}

impl Session {
    /// The object database of the client, loaded on first use.
    fn object_db(&self) -> Result<Arc<ObjectDb>, SessionError> {
        if let Some(db) = self.object_db.get() {
            return db
                .clone()
                .ok_or_else(|| SessionError::NotFound("Bin/pack.bin".to_owned()));
        }
        let loaded = self.load_object_db()?;
        let _ = self.object_db.set(Some(loaded.clone()));
        Ok(loaded)
    }

    fn load_object_db(&self) -> Result<Arc<ObjectDb>, SessionError> {
        let entry = "Bin/pack.bin";
        let raw = match self.base_pak() {
            Some(base) => self
                .with_pak(base, |open| {
                    let e = open
                        .pak
                        .entries()
                        .iter()
                        .find(|e| e.path.as_str().eq_ignore_ascii_case(entry))
                        .cloned()
                        .ok_or_else(|| SessionError::NotFound(entry.to_owned()))?;
                    open.pak
                        .read(&e, adv_core::Layer::Raw)
                        .map(|(d, _)| d)
                        .map_err(|e| SessionError::Failed(format!("{entry}: {e}")))
                })
                .map_err(|e| SessionError::Failed(format!("{}: {e}", base.display())))?,
            None => self
                .loose_db(entry)
                .ok_or_else(|| SessionError::NotFound(entry.to_owned()))?,
        };
        if adv_core::db::probe_layout(&raw) != adv_core::db::Layout::Bits32 {
            return Err(SessionError::Failed(
                "the resource database is not of the 32-bit layout (Cloud Pirates 1.1–1.2 is required)"
                    .to_owned(),
            ));
        }
        let payload = adv_core::db::inflate_db(raw.as_slice(), &self.limits)
            .map_err(|e| SessionError::Failed(format!("{entry}: {e}")))?;
        let db = adv_core::db32::parse(&payload, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{entry}: {e}")))?;
        let fixes = adv_core::fixes::parse_fixes(&payload, db.data.end, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{entry}: {e}")))?;
        Ok(Arc::new(ObjectDb { payload, db, fixes }))
    }

    /// The ship `vessel` (a `VesselResource` resource name or a part of one) as the Cloud
    /// Pirates database assembles it.
    ///
    /// # Errors
    ///
    /// Fails when the client has no 32-bit database, when no `VesselResource` matches, or when
    /// the database cannot be read.
    pub fn ship(&self, vessel: &str) -> Result<Ship, SessionError> {
        let object_db = self.object_db()?;
        let graph = adv_core::dbgraph::Graph::new(
            &object_db.db,
            &object_db.payload,
            &object_db.fixes,
            &self.limits,
        )
        .map_err(|e| SessionError::Failed(format!("Bin/pack.bin: {e}")))?;
        adv_core::vessel::read_ship(&graph, vessel).map_err(|e| SessionError::Failed(e.to_string()))
    }

    /// Every `VesselResource` of the client database, by resource name.
    ///
    /// # Errors
    ///
    /// Fails when the client has no readable 32-bit database.
    pub fn vessels(&self) -> Result<Vec<String>, SessionError> {
        let object_db = self.object_db()?;
        let mut out: Vec<String> = object_db
            .db
            .files
            .iter()
            .filter(|f| f.name.ends_with("(VesselResource).xdb"))
            .map(|f| f.name.clone())
            .collect();
        out.sort();
        Ok(out)
    }
}

fn indent(n: usize) -> String {
    "  ".repeat(n)
}

fn tail(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// File name of an effect, particle or project resource: the last path part without the
/// `.xdb` extension and without the `(VisObjectTemplate)`-style type suffix.
fn fx_name(name: &str) -> &str {
    let n = tail(name).trim_end_matches(".xdb");
    n.rfind(".(").map_or(n, |i| &n[..i])
}

fn clip(clip: &adv_core::vessel::Clip) -> String {
    let file = tail(&clip.resource).trim_end_matches(".xdb");
    if clip.name.is_empty() || file.contains(&clip.name) {
        file.to_owned()
    } else {
        format!("{file} ({})", clip.name)
    }
}

fn actions_text(out: &mut String, level: usize, a: &Actions) {
    if !a.kinds.is_empty() {
        out.push_str(&format!(
            "{}actions: {}\n",
            indent(level),
            a.kinds.join(", ")
        ));
    }
    for e in &a.effects {
        let particle = e
            .particle_animation
            .as_deref()
            .map(|p| format!(" [{}]", fx_name(p)))
            .unwrap_or_default();
        let slot = e
            .slot
            .as_deref()
            .map(|s| format!(" at {s}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "{}effect {}{slot}{particle} ({})\n",
            indent(level),
            fx_name(&e.template),
            e.action
        ));
    }
    for s in &a.sounds {
        let slot = s
            .slot
            .as_deref()
            .map(|s| format!(" at {s}"))
            .unwrap_or_default();
        let project = fx_name(&s.project);
        out.push_str(&format!(
            "{}sound {} [{project}]{slot} ({})\n",
            indent(level),
            s.event,
            s.actions.join(", ")
        ));
    }
    for c in &a.clips {
        out.push_str(&format!("{}clip {}\n", indent(level), clip(c)));
    }
}

fn model_text(out: &mut String, level: usize, m: &adv_core::vessel::Model) {
    out.push_str(&format!(
        "{}geometry {}\n",
        indent(level),
        tail(&m.geometry).trim_end_matches(".xdb")
    ));
    if let Some(p) = &m.particle_animation {
        out.push_str(&format!("{}particles {}\n", indent(level), fx_name(p)));
    }
    for c in &m.clips {
        out.push_str(&format!("{}clip {}\n", indent(level), clip(c)));
    }
    for s in &m.slots {
        let [x, y, z] = s.position;
        let [qx, qy, qz, qw] = s.rotation;
        out.push_str(&format!(
            "{}slot {}  at ({x:.3}, {y:.3}, {z:.3})  rot ({qx:.3}, {qy:.3}, {qz:.3}, {qw:.3})\n",
            indent(level),
            s.name
        ));
    }
}

/// The ship as an indented listing.
#[must_use]
pub fn ship_text(ship: &Ship) -> String {
    let mut out = format!("{}\n", ship.vessel);
    actions_text(&mut out, 1, &ship.own);
    for item in &ship.equipment {
        let class = item.class.as_deref().unwrap_or("-");
        out.push_str(&format!(
            "  item {}  [{class}]\n",
            tail(&item.name).trim_end_matches(".xdb")
        ));
        for c in &item.components {
            let name = if c.name.is_empty() {
                "(embedded)".to_owned()
            } else {
                tail(&c.name).trim_end_matches(".xdb").to_owned()
            };
            out.push_str(&format!("    component {name}\n"));
            for a in c.attach.iter().chain(c.also.iter()) {
                let slot = a.slot.as_deref().unwrap_or("(root)");
                out.push_str(&format!(
                    "      attached to {slot}  ({})\n",
                    a.action.trim_start_matches("VesselAttach")
                ));
                model_text(&mut out, 7, &a.model);
            }
            if !c.aim_bones.is_empty() {
                out.push_str(&format!(
                    "      aim animation rotates {}\n",
                    c.aim_bones.join(", ")
                ));
            }
            if !c.states.is_empty() {
                let states: Vec<String> = c
                    .states
                    .iter()
                    .map(|s| match &s.preset {
                        Some(p) if p.name != s.name => format!("{}={}", s.name, p.name),
                        _ => s.name.clone(),
                    })
                    .collect();
                out.push_str(&format!(
                    "      visual states ({}): {}\n",
                    states.len(),
                    states.join(", ")
                ));
            }
            actions_text(&mut out, 6, &c.actions);
        }
    }
    out
}

fn slot_json(s: &adv_core::vessel::Slot) -> serde_json::Value {
    serde_json::json!({
        "name": s.name,
        "position": s.position,
        "rotation": s.rotation,
    })
}

fn clip_json(c: &adv_core::vessel::Clip) -> serde_json::Value {
    serde_json::json!({ "name": c.name, "resource": c.resource })
}

fn model_json(m: &adv_core::vessel::Model) -> serde_json::Value {
    serde_json::json!({
        "kind": m.kind,
        "name": m.name,
        "template": m.template,
        "geometry": m.geometry,
        "particleAnimation": m.particle_animation,
        "clips": m.clips.iter().map(clip_json).collect::<Vec<_>>(),
        "slots": m.slots.iter().map(slot_json).collect::<Vec<_>>(),
    })
}

fn actions_json(a: &Actions) -> serde_json::Value {
    serde_json::json!({
        "kinds": a.kinds,
        "effects": a.effects.iter().map(|e| serde_json::json!({
            "slot": e.slot, "template": e.template,
            "particleAnimation": e.particle_animation, "geometry": e.geometry, "action": e.action,
        })).collect::<Vec<_>>(),
        "sounds": a.sounds.iter().map(|s| serde_json::json!({
            "event": s.event, "project": s.project, "projectFile": s.project_file,
            "banks": s.banks, "slot": s.slot, "actions": s.actions,
        })).collect::<Vec<_>>(),
        "clips": a.clips.iter().map(clip_json).collect::<Vec<_>>(),
    })
}

fn params_json(p: &adv_core::vessel::PresetParams) -> serde_json::Value {
    serde_json::json!({
        "bump": p.bump, "effectMask": p.effect_mask, "envReflection": p.env_reflection,
        "envSpecular": p.env_specular, "damage": p.damage, "damageMask": p.damage_mask,
        "colorMask": p.color_mask,
    })
}

/// The ship as a JSON document (`schema: adv.vessel/1`).
#[must_use]
pub fn ship_json(ship: &Ship) -> String {
    let items: Vec<serde_json::Value> = ship
        .equipment
        .iter()
        .map(|item| {
            let components: Vec<serde_json::Value> = item
                .components
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "name": c.name,
                        "attach": c.attach.as_ref().map(|a| serde_json::json!({
                            "slot": a.slot, "action": a.action, "model": model_json(&a.model),
                        })),
                        "also": c.also.iter().map(|a| serde_json::json!({
                            "slot": a.slot, "action": a.action, "model": model_json(&a.model),
                        })).collect::<Vec<_>>(),
                        "aimBones": c.aim_bones,
                        "states": c.states.iter().map(|s| serde_json::json!({
                            "name": s.name,
                            "preset": s.preset.as_ref().map(|p| serde_json::json!({
                                "name": p.name, "groups": p.groups,
                                "entries": p.entries.iter().map(|e| serde_json::json!({
                                    "element": e.element, "diffuse": e.diffuse,
                                    "params": params_json(&e.params),
                                })).collect::<Vec<_>>(),
                            })),
                        })).collect::<Vec<_>>(),
                        "actions": actions_json(&c.actions),
                    })
                })
                .collect();
            serde_json::json!({ "name": item.name, "class": item.class, "components": components })
        })
        .collect();
    let doc = serde_json::json!({
        "schema": "adv.vessel/1",
        "vessel": ship.vessel,
        "own": actions_json(&ship.own),
        "equipment": items,
    });
    serde_json::to_string_pretty(&doc).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Ship {
        let clip = adv_core::vessel::Clip {
            name: "idle".into(),
            resource: "A/B.(SkeletalAnimation).xdb".into(),
        };
        let model = adv_core::vessel::Model {
            kind: "StaticObject".into(),
            name: "Parts/Board.(StaticObject).xdb".into(),
            template: "Parts/Board.(VisObjectTemplate).xdb".into(),
            geometry: "Parts/Board.(Geometry).xdb".into(),
            particle_animation: None,
            clips: vec![clip],
            slots: vec![adv_core::vessel::Slot {
                name: "CannonMuzzle".into(),
                position: [1.0, 2.0, 3.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
            }],
        };
        let sound = adv_core::vessel::Sound {
            event: "Cannons/Small".into(),
            project: "SFX/ASS.(FMODProject).xdb".into(),
            project_file: Some("Solo/SFX/ASS.bev".into()),
            banks: vec!["Solo/SFX/ASS.bsb".into()],
            slot: Some("CannonMuzzle".into()),
            actions: vec!["SoundAction".into()],
        };
        let effect = adv_core::vessel::Effect {
            slot: Some("CannonMuzzle".into()),
            template: "FX/Shot.(VisObjectTemplate).xdb".into(),
            particle_animation: Some("FX/Shot.(ParticleAnimation).xdb".into()),
            geometry: Some("FX/Shot.(Geometry).xdb".into()),
            action: "AttachVisObjectAction".into(),
        };
        Ship {
            vessel: "Ships/Ship1.(VesselResource).xdb".into(),
            own: Actions::default(),
            equipment: vec![adv_core::vessel::Item {
                name: "Ships/Ship1/Hull/V_1_1.(VesselItem).xdb".into(),
                class: None,
                components: vec![adv_core::vessel::Component {
                    name: "Parts/Board.(VesselComponent).xdb".into(),
                    also: Vec::new(),
                    attach: Some(adv_core::vessel::Attach {
                        slot: Some("Slot_Board".into()),
                        action: "VesselAttachStaticObjectAction".into(),
                        model,
                    }),
                    actions: Actions {
                        kinds: vec!["SoundAction".into()],
                        effects: vec![effect],
                        sounds: vec![sound],
                        clips: Vec::new(),
                    },
                    states: vec![adv_core::vessel::State {
                        name: "Color_01".into(),
                        preset: None,
                    }],
                    aim_bones: vec!["Head".into()],
                }],
            }],
        }
    }

    #[test]
    fn text_and_json_list_the_parts_slots_clips_and_sounds() {
        let ship = sample();
        let t = ship_text(&ship);
        assert!(t.starts_with("Ships/Ship1.(VesselResource).xdb\n"));
        assert!(t.contains("item V_1_1.(VesselItem)  [-]\n"));
        assert!(t.contains("component Board.(VesselComponent)\n"));
        assert!(t.contains("attached to Slot_Board  (StaticObjectAction)\n"));
        assert!(t.contains("geometry Board.(Geometry)\n"));
        assert!(t.contains("clip B.(SkeletalAnimation) (idle)\n"));
        assert!(t.contains("slot CannonMuzzle  at (1.000, 2.000, 3.000)"));
        assert!(t.contains("sound Cannons/Small [ASS] at CannonMuzzle (SoundAction)\n"));
        assert!(t.contains("effect Shot at CannonMuzzle [Shot] (AttachVisObjectAction)\n"));
        assert!(t.contains("visual states (1): Color_01\n"));
        let j: serde_json::Value = serde_json::from_str(&ship_json(&ship)).expect("json");
        assert_eq!(j["schema"], "adv.vessel/1");
        let comp = &j["equipment"][0]["components"][0];
        assert_eq!(comp["attach"]["slot"], "Slot_Board");
        assert_eq!(comp["attach"]["model"]["slots"][0]["position"][2], 3.0);
        assert_eq!(comp["actions"]["sounds"][0]["event"], "Cannons/Small");
        assert_eq!(comp["aimBones"][0], "Head");
    }
}
