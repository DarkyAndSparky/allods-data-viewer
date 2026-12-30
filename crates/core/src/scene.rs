//! A glTF scene of several models: the composite export.
//!
//! [`Scene`] collects buffer views, accessors, nodes, meshes, skins, animations, materials
//! and pictures and writes one binary glTF file. [`Scene::add_model`] appends one geometry
//! with its skeleton, its textured parts and its clips, as a group of nodes that can hang
//! under a node added before (a bone of another model, a slot); [`Scene::add_clip`] appends
//! an animation made of clips that each animate the bones of one model. The single-model
//! writer of [`crate::geometry::Geometry::to_glb_textured`] is the app's export; this one is
//! for the `adv vessel export` folder.

use crate::error::{Error, Result};
use crate::geometry::{Geometry, MeshPart};
use std::collections::HashMap;

/// A node of the scene: its index.
pub type Node = usize;

/// What [`Scene::add_model`] appends for one model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddedModel {
    /// The group node every node of the model hangs under.
    pub group: Node,
    /// The node of every bone, by name (empty for a model without a usable skeleton).
    pub bones: HashMap<String, Node>,
    /// The node that carries the mesh.
    pub mesh: Node,
    /// Whether the mesh is skinned.
    pub skinned: bool,
}

/// One model to append.
#[derive(Debug, Clone, Copy)]
pub struct ModelInput<'a> {
    /// Name of the group node.
    pub name: &'a str,
    /// The geometry.
    pub geometry: &'a Geometry,
    /// The parts with their pictures (see [`MeshPart`]).
    pub parts: &'a [MeshPart],
    /// Where the group hangs; `None` makes it a root of the scene.
    pub parent: Option<Node>,
    /// Translation of the group node.
    pub translation: [f32; 3],
    /// Rotation (quaternion `x y z w`) of the group node.
    pub rotation: [f32; 4],
}

/// The scene under construction.
#[derive(Debug, Default)]
pub struct Scene {
    bin: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
    nodes: Vec<String>,
    children: Vec<Vec<Node>>,
    meshes: Vec<String>,
    skins: Vec<String>,
    animations: Vec<String>,
    materials: Vec<String>,
    images: Vec<String>,
    textures: Vec<String>,
    pictures: Vec<Vec<u8>>,
}

fn clean(s: &str) -> String {
    s.replace(['\\', '"'], "_")
}

fn nums(v: &[f32]) -> String {
    v.iter()
        .map(|x| format!("{x}"))
        .collect::<Vec<_>>()
        .join(",")
}

impl Scene {
    /// A new scene.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn align(&mut self) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
    }

    /// A buffer view with a copy of `bytes` (`target` 34962 for vertex data, 34963 for
    /// indices, none otherwise).
    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        self.align();
        let at = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let n = self.views.len();
        self.views.push(match target {
            0 => format!(
                r#"{{"buffer":0,"byteOffset":{at},"byteLength":{}}}"#,
                bytes.len()
            ),
            t => format!(
                r#"{{"buffer":0,"byteOffset":{at},"byteLength":{},"target":{t}}}"#,
                bytes.len()
            ),
        });
        n
    }

    fn accessor(&mut self, json: String) -> usize {
        let n = self.accessors.len();
        self.accessors.push(json);
        n
    }

    /// A node without children; its index. Children are added by [`Scene::add_child`].
    fn node(&mut self, json: String) -> Node {
        let n = self.nodes.len();
        self.nodes.push(json);
        self.children.push(Vec::new());
        n
    }

    /// Adds `child` to the children of `parent`.
    ///
    /// # Errors
    ///
    /// Fails when one of the nodes does not exist.
    pub fn add_child(&mut self, parent: Node, child: Node) -> Result<()> {
        let kids = self
            .children
            .get_mut(parent)
            .ok_or_else(|| Error::format("scene: no such parent node"))?;
        if child >= self.nodes.len() {
            return Err(Error::format("scene: no such child node"));
        }
        if !kids.contains(&child) {
            kids.push(child);
        }
        Ok(())
    }

    /// A picture as a texture; the same picture is stored once.
    fn picture(&mut self, png: &[u8]) -> usize {
        if let Some(i) = self.pictures.iter().position(|p| p == png) {
            return i;
        }
        let view = self.view(png, 0);
        self.images
            .push(format!(r#"{{"bufferView":{view},"mimeType":"image/png"}}"#));
        let source = self.images.len() - 1;
        self.textures
            .push(format!(r#"{{"sampler":0,"source":{source}}}"#));
        self.pictures.push(png.to_vec());
        self.textures.len() - 1
    }

    fn material(&mut self, texture: Option<usize>, emissive: Option<usize>, name: &str) -> usize {
        let n = self.materials.len();
        let base = match texture {
            Some(t) => format!(r#""baseColorTexture":{{"index":{t}}},"#),
            None => r#""baseColorFactor":[0.79,0.725,0.56,1],"#.to_owned(),
        };
        let glow = emissive
            .map(|e| format!(r#","emissiveTexture":{{"index":{e}}},"emissiveFactor":[1,1,1]"#))
            .unwrap_or_default();
        self.materials.push(format!(
            r#"{{"name":"{}","pbrMetallicRoughness":{{{base}"metallicFactor":0,"roughnessFactor":1}},"doubleSided":true{glow}}}"#,
            clean(name)
        ));
        n
    }

    /// Appends a model with its skeleton and returns its nodes.
    ///
    /// A model with a readable skeleton and vertex weights becomes a group node, a
    /// `Skeleton` node with the bones (translation and rotation from the rest pose, a uniform
    /// scale when the stored matrices carry one), and a mesh node bound to them; without one
    /// it is a group node with a static mesh node. Parts whose index range does not fit the
    /// mesh are skipped; with no usable part the mesh is one primitive.
    ///
    /// # Errors
    ///
    /// Fails when the mesh has no vertices or no triangles.
    pub fn add_model(&mut self, m: &ModelInput<'_>) -> Result<AddedModel> {
        let g = m.geometry;
        if g.stride == 0 || g.vertex_data.is_empty() || g.indices.is_empty() {
            return Err(Error::format(
                "scene: the mesh has no vertices or no triangles",
            ));
        }
        let verts = g.vertices();
        if verts.is_empty() {
            return Err(Error::format(
                "scene: the mesh has no vertices or no triangles",
            ));
        }
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut pos = Vec::with_capacity(verts.len() * 12);
        let mut uv = Vec::with_capacity(verts.len() * 8);
        for v in &verts {
            for k in 0..3 {
                min[k] = min[k].min(v.pos[k]);
                max[k] = max[k].max(v.pos[k]);
                pos.extend(v.pos[k].to_le_bytes());
            }
            for c in v.uv {
                uv.extend(c.to_le_bytes());
            }
        }
        let mut idx = Vec::with_capacity(g.indices.len() * 2);
        for i in &g.indices {
            idx.extend(i.to_le_bytes());
        }
        // Reserve the indices of the nodes first: the group, the skeleton, the bones, the mesh.
        let skeleton = g.skeleton().ok().filter(|s| !s.bones.is_empty());
        let skin = g.skin();
        let rigged = match (&skeleton, &skin) {
            (Some(s), Some(w)) => {
                !s.bones.is_empty()
                    && s.bones.len() <= 255
                    && w.len() == verts.len()
                    && s.is_forest()
            }
            _ => false,
        };
        let bones = if rigged {
            skeleton.as_ref().expect("read above").bones.len()
        } else {
            0
        };
        let group = self.nodes.len();
        let skeleton_node = group + 1;
        let bone_node = |k: usize| group + 1 + usize::from(rigged) + k;
        let mesh_node = group + 1 + usize::from(rigged) + bones;
        for _ in 0..1 + usize::from(rigged) + bones + 1 {
            self.nodes.push(String::new());
            self.children.push(Vec::new());
        }
        // The attributes.
        let a_pos = self.view(&pos, 34962);
        let a_uv = self.view(&uv, 34962);
        let a_idx = self.view(&idx, 34963);
        let acc_pos = self.accessor(format!(
            r#"{{"bufferView":{a_pos},"componentType":5126,"count":{},"type":"VEC3","min":[{}],"max":[{}]}}"#,
            verts.len(),
            nums(&min),
            nums(&max)
        ));
        let acc_uv = self.accessor(format!(
            r#"{{"bufferView":{a_uv},"componentType":5126,"count":{},"type":"VEC2"}}"#,
            verts.len()
        ));
        let mut attrs = format!(r#""POSITION":{acc_pos},"TEXCOORD_0":{acc_uv}"#);
        let mut skin_json = String::new();
        let mut bone_nodes = HashMap::new();
        if let Some(s) = skeleton.as_ref().filter(|_| rigged) {
            let n = s.bones.len();
            let world = s.world_pose();
            let mut local = s.local_pose();
            // A bone matrix may carry a uniform scale; the node keeps the ratio of its scale to
            // its parent's, the rotation is normalised.
            let scale_of = |m: &[f32; 9]| (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
            let a: Vec<f32> = world.iter().map(|(m, _)| scale_of(m)).collect();
            let mut node_scale = vec![1.0f32; n];
            let mut proper = true;
            for (i, b) in s.bones.iter().enumerate() {
                let ap = b.parent.map_or(1.0, |p| a[p]);
                if a[i] < 1e-6 || ap < 1e-6 {
                    proper = false;
                }
                let (r, t) = &mut local[i];
                for x in r.iter_mut() {
                    *x /= a[i] * ap;
                }
                for x in t.iter_mut() {
                    *x /= ap * ap;
                }
                node_scale[i] = a[i] / ap;
                let det = r[0] * (r[4] * r[8] - r[5] * r[7]) - r[1] * (r[3] * r[8] - r[5] * r[6])
                    + r[2] * (r[3] * r[7] - r[4] * r[6]);
                if (det - 1.0).abs() >= 1e-2 || !t.iter().all(|c| c.is_finite()) {
                    proper = false;
                }
            }
            if proper {
                let skin = skin.as_ref().expect("read above");
                let mut joints = Vec::with_capacity(verts.len() * 4);
                let mut weights = Vec::with_capacity(verts.len() * 4);
                for s in skin {
                    for b in s.bones {
                        joints.push(b.filter(|&b| usize::from(b) < n).unwrap_or(0));
                    }
                    let mut w = s.weights;
                    for (k, b) in s.bones.iter().enumerate() {
                        if b.is_none_or(|b| usize::from(b) >= n) {
                            w[k] = 0;
                        }
                    }
                    let sum: u32 = w.iter().map(|&x| u32::from(x)).sum();
                    if sum == 0 {
                        w = [255, 0, 0, 0];
                    } else if let Some(big) = (0..4).max_by_key(|&k| w[k]) {
                        let fixed = i64::from(w[big]) + 255 - i64::from(sum);
                        w[big] = u8::try_from(fixed.clamp(0, 255)).unwrap_or(255);
                    }
                    weights.extend(w);
                }
                let mut ibm = Vec::with_capacity(n * 64);
                for b in &s.bones {
                    let m = &b.matrix;
                    for j in 0..3 {
                        for c in [m[j * 3], m[j * 3 + 1], m[j * 3 + 2], 0.0f32] {
                            ibm.extend(c.to_le_bytes());
                        }
                    }
                    for c in [b.position[0], b.position[1], b.position[2], 1.0f32] {
                        ibm.extend(c.to_le_bytes());
                    }
                }
                let v_joints = self.view(&joints, 34962);
                let v_weights = self.view(&weights, 34962);
                let v_ibm = self.view(&ibm, 0);
                let acc_joints = self.accessor(format!(
                    r#"{{"bufferView":{v_joints},"componentType":5121,"count":{},"type":"VEC4"}}"#,
                    verts.len()
                ));
                let acc_weights = self.accessor(format!(
                    r#"{{"bufferView":{v_weights},"componentType":5121,"normalized":true,"count":{},"type":"VEC4"}}"#,
                    verts.len()
                ));
                let acc_ibm = self.accessor(format!(
                    r#"{{"bufferView":{v_ibm},"componentType":5126,"count":{n},"type":"MAT4"}}"#
                ));
                attrs.push_str(&format!(
                    r#","JOINTS_0":{acc_joints},"WEIGHTS_0":{acc_weights}"#
                ));
                skin_json = format!(r#","skin":{}"#, self.skins.len());
                self.skins.push(format!(
                    r#"{{"name":"{}","inverseBindMatrices":{acc_ibm},"joints":[{}],"skeleton":{skeleton_node}}}"#,
                    clean(m.name),
                    (0..n).map(|k| bone_node(k).to_string()).collect::<Vec<_>>().join(",")
                ));
                for (i, b) in s.bones.iter().enumerate() {
                    let (r, t) = &local[i];
                    let q = crate::geometry::quaternion(r);
                    let sc = node_scale[i];
                    let scale = if (sc - 1.0).abs() > 1e-4 {
                        format!(r#","scale":[{sc},{sc},{sc}]"#)
                    } else {
                        String::new()
                    };
                    self.nodes[bone_node(i)] = format!(
                        r#"{{"name":"{}","translation":[{}],"rotation":[{}]{}}}"#,
                        clean(&b.name),
                        nums(t),
                        nums(&q),
                        scale
                    );
                    let parent = b.parent.map_or(skeleton_node, bone_node);
                    self.children[parent].push(bone_node(i));
                    bone_nodes.insert(b.name.clone(), bone_node(i));
                }
                self.nodes[skeleton_node] = r#"{"name":"Skeleton"}"#.to_owned();
            }
        }
        // The parts.
        let total = g.indices.len();
        let mut prims = Vec::new();
        let mut plain = false;
        for p in m.parts {
            let (Some(a), Some(z)) = (
                usize::try_from(p.index_begin).ok(),
                usize::try_from(p.index_end).ok(),
            ) else {
                continue;
            };
            let z = if p.index_end == u32::MAX { total } else { z };
            if a >= z || z > total {
                continue;
            }
            let acc = self.accessor(format!(
                r#"{{"bufferView":{a_idx},"byteOffset":{},"componentType":5123,"count":{},"type":"SCALAR"}}"#,
                a * 2,
                z - a
            ));
            let texture = p.png.as_deref().map(|png| self.picture(png));
            let emissive = p.fx_png.as_deref().map(|png| self.picture(png));
            let material = self.material(texture, emissive, "");
            plain |= texture.is_none();
            prims.push(format!(
                r#"{{"attributes":{{{attrs}}},"indices":{acc},"material":{material}}}"#
            ));
        }
        if prims.is_empty() {
            let material = self.material(None, None, "");
            plain = true;
            prims.push(format!(
                r#"{{"attributes":{{{attrs}}},"indices":{acc_idx_default},"material":{material}}}"#,
                acc_idx_default = {
                    let n = self.accessors.len();
                    self.accessor(format!(
                        r#"{{"bufferView":{a_idx},"componentType":5123,"count":{},"type":"SCALAR"}}"#,
                        total
                    ));
                    n
                }
            ));
        }
        let _ = plain;
        let mesh_index = self.meshes.len();
        self.meshes.push(format!(
            r#"{{"name":"{}","primitives":[{}]}}"#,
            clean(m.name),
            prims.join(",")
        ));
        let skin_attr = if skin_json.is_empty() {
            String::new()
        } else {
            skin_json.clone()
        };
        self.nodes[mesh_node] = format!(
            r#"{{"name":"{}","mesh":{mesh_index}{skin_attr}}}"#,
            clean(m.name)
        );
        self.nodes[group] = format!(
            r#"{{"name":"{}","translation":[{}],"rotation":[{}]}}"#,
            clean(m.name),
            nums(&m.translation),
            nums(&m.rotation)
        );
        if !bone_nodes.is_empty() {
            self.children[group].push(skeleton_node);
        }
        self.children[group].push(mesh_node);
        if let Some(parent) = m.parent {
            self.add_child(parent, group)?;
        }
        let skinned_model = !bone_nodes.is_empty();
        Ok(AddedModel {
            group,
            bones: bone_nodes,
            mesh: mesh_node,
            skinned: skinned_model,
        })
    }

    /// Appends an animation: for every `(clip, bones)` the tracks of the clip bound by bone
    /// name to nodes; tracks without a bone and bones without a track are left out.
    ///
    /// # Errors
    ///
    /// Fails when no track of any clip meets a node.
    pub fn add_clip(
        &mut self,
        name: &str,
        sources: &[(&crate::animation::Clip, &HashMap<String, Node>)],
    ) -> Result<()> {
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        for (clip, bones) in sources {
            let mut bound: Vec<(usize, Node)> = Vec::new();
            if clip.names.is_empty() {
                continue;
            }
            for (t, n) in clip.names.iter().enumerate() {
                if let Some(node) = bones.get(n)
                    && !bound.iter().any(|(_, b)| b == node)
                {
                    bound.push((t, *node));
                }
            }
            let frames = usize::from(clip.frames);
            if frames == 0 || bound.is_empty() {
                continue;
            }
            let fps = f32::from(clip.fps.max(1));
            let mut times = Vec::with_capacity(frames * 4);
            for f in 0..frames {
                times.extend((f as f32 / fps).to_le_bytes());
            }
            let v_times = self.view(&times, 0);
            let a_times = self.accessor(format!(
                r#"{{"bufferView":{v_times},"componentType":5126,"count":{frames},"type":"SCALAR","min":[0],"max":[{}]}}"#,
                (frames - 1) as f32 / fps
            ));
            for (track, node) in bound {
                let poses = &clip.tracks[track];
                if poses.len() < frames {
                    continue;
                }
                for (path, comps) in [("translation", 3usize), ("rotation", 4)] {
                    let mut data = Vec::with_capacity(frames * comps * 4);
                    for p in &poses[..frames] {
                        if comps == 3 {
                            for c in p.position {
                                data.extend(c.to_le_bytes());
                            }
                        } else {
                            for c in p.rotation {
                                data.extend(c.to_le_bytes());
                            }
                        }
                    }
                    let v = self.view(&data, 0);
                    let kind = if comps == 3 { "VEC3" } else { "VEC4" };
                    let a = self.accessor(format!(
                        r#"{{"bufferView":{v},"componentType":5126,"count":{frames},"type":"{kind}"}}"#
                    ));
                    let sampler = samplers.len();
                    samplers.push(format!(
                        r#"{{"input":{a_times},"output":{a},"interpolation":"LINEAR"}}"#
                    ));
                    channels.push(format!(
                        r#"{{"sampler":{sampler},"target":{{"node":{node},"path":"{path}"}}}}"#
                    ));
                }
            }
        }
        if channels.is_empty() {
            return Err(Error::format(
                "scene: no track of the clip meets a bone of the models",
            ));
        }
        self.animations.push(format!(
            r#"{{"name":"{}","samplers":[{}],"channels":[{}]}}"#,
            clean(name),
            samplers.join(","),
            channels.join(",")
        ));
        Ok(())
    }

    /// Appends an empty node (a slot, a mount point) and returns its index.
    ///
    /// # Errors
    ///
    /// Fails when the parent does not exist.
    pub fn empty(
        &mut self,
        name: &str,
        parent: Option<Node>,
        translation: [f32; 3],
        rotation: [f32; 4],
    ) -> Result<Node> {
        let node = self.node(format!(
            r#"{{"name":"{}","translation":[{}],"rotation":[{}]}}"#,
            clean(name),
            nums(&translation),
            nums(&rotation)
        ));
        if let Some(p) = parent {
            self.add_child(p, node)?;
        }
        Ok(node)
    }

    /// Writes the binary glTF file; `roots` are the nodes of the scene.
    ///
    /// # Errors
    ///
    /// Fails when the buffer grows beyond 4 GiB.
    pub fn finish(mut self, roots: &[Node]) -> Result<Vec<u8>> {
        self.align();
        u32::try_from(self.bin.len())
            .map_err(|_| Error::limit("scene: the buffer is too large for glTF"))?;
        let mut extras = String::new();
        if !self.skins.is_empty() {
            extras.push_str(&format!(r#""skins":[{}],"#, self.skins.join(",")));
        }
        if !self.animations.is_empty() {
            extras.push_str(&format!(r#""animations":[{}],"#, self.animations.join(",")));
        }
        let mut media = String::new();
        if !self.materials.is_empty() {
            media.push_str(&format!(r#""materials":[{}],"#, self.materials.join(",")));
        }
        if !self.images.is_empty() {
            media.push_str(&format!(
                r#""textures":[{}],"images":[{}],"samplers":[{{"magFilter":9729,"minFilter":9987,"wrapS":10497,"wrapT":10497}}],"#,
                self.textures.join(","),
                self.images.join(",")
            ));
        }
        let roots: Vec<String> = roots.iter().map(ToString::to_string).collect();
        // The documents are glued from text pieces; a node that is not a JSON object must not
        // reach a viewer.
        if let Some(bad) = self.nodes.iter().find(|b| !b.ends_with('}')) {
            return Err(Error::format(format!(
                "scene node is not a JSON object: {}",
                &bad[..bad.len().min(80)]
            )));
        }
        let nodes: Vec<String> = self
            .nodes
            .iter()
            .zip(&self.children)
            .map(|(body, kids)| {
                if kids.is_empty() {
                    body.clone()
                } else {
                    let list: Vec<String> = kids.iter().map(ToString::to_string).collect();
                    format!(
                        r#"{},"children":[{}]}}"#,
                        &body[..body.len() - 1],
                        list.join(",")
                    )
                }
            })
            .collect();
        let json = format!(
            concat!(
                r#"{{"asset":{{"version":"2.0","generator":"Allods Data Viewer"}},"#,
                r#""scene":0,"scenes":[{{"nodes":[{roots}]}}],"nodes":[{nodes}],{skins}"#,
                r#""meshes":[{meshes}],{materials}"#,
                r#""accessors":[{accessors}],"bufferViews":[{views}],"buffers":[{{"byteLength":{len}}}]}}"#
            ),
            roots = roots.join(","),
            nodes = nodes.join(","),
            skins = extras,
            meshes = self.meshes.join(","),
            materials = media,
            accessors = self.accessors.join(","),
            views = self.views.join(","),
            len = self.bin.len(),
        );
        let mut json = json.into_bytes();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let total = 12 + 8 + json.len() + 8 + self.bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend(b"glTF");
        out.extend(2u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out.extend((self.bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(self.bin);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Geometry;

    fn quad() -> Geometry {
        let corners: [[f32; 3]; 4] = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let mut vertex_data = Vec::new();
        for p in corners {
            for c in p {
                vertex_data.extend(c.to_le_bytes());
            }
            for c in [0.0f32, 0.0] {
                vertex_data.extend(c.to_le_bytes());
            }
            vertex_data.extend([0u8; 12]);
        }
        Geometry {
            vertex_data,
            stride: 24,
            indices: vec![0, 1, 2, 0, 2, 3],
            tail_block: 0,
            tail: Vec::new(),
        }
    }

    fn input<'a>(
        name: &'a str,
        geometry: &'a Geometry,
        parts: &'a [MeshPart],
        parent: Option<Node>,
    ) -> ModelInput<'a> {
        ModelInput {
            name,
            geometry,
            parts,
            parent,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
        }
    }

    #[test]
    fn two_models_make_one_scene() {
        let g = quad();
        let mut scene = Scene::new();
        let a = scene
            .add_model(&input("Hull", &g, &[], None))
            .expect("model");
        let parts = [MeshPart {
            index_begin: 0,
            index_end: 3,
            png: Some(vec![1, 2, 3]),
            fx_png: None,
        }];
        let mut b = input("Board", &g, &parts, Some(a.group));
        b.translation = [1.0, 2.0, 3.0];
        let b = scene.add_model(&b).expect("model");
        assert_eq!(a.mesh, 1);
        assert!(!a.skinned);
        let glb = scene.finish(&[a.group]).expect("glb");
        let json_len = u32::from_le_bytes(glb[12..16].try_into().expect("4")) as usize;
        let text = String::from_utf8_lossy(&glb[20..20 + json_len]).into_owned();
        assert!(text.contains(r#""name":"Hull""#));
        assert!(text.contains(r#""name":"Board""#));
        assert!(text.contains(r#""translation":[1,2,3]"#));
        // The hull lists its mesh and the board; the board lists its own mesh.
        assert!(text.contains(r#""children":[1,2]"#));
        assert!(text.contains(r#""children":[3]"#));
        assert!(text.contains(r#""textures":["#));
        assert_eq!(b.group, 2);
        assert!(glb.windows(3).any(|w| w == [1, 2, 3]));
    }

    fn rigged_triangle() -> Geometry {
        let mut vb = Vec::new();
        for p in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 1.0]] {
            for c in p {
                vb.extend(c.to_le_bytes());
            }
            vb.extend([0u8; 16]);
            vb.extend([100, 155, 0, 0, 3, 6, 255, 255]);
        }
        Geometry {
            vertex_data: vb,
            stride: 36,
            indices: vec![0, 1, 2],
            tail_block: 0,
            tail: crate::skeleton::tests::sample(),
        }
    }

    fn clip(names: &[&str]) -> crate::animation::Clip {
        let pose = crate::animation::Pose {
            position: [1.0, 2.0, 3.0],
            scale: 1.0,
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        crate::animation::Clip {
            fps: 30,
            frames: 2,
            tracks: vec![vec![pose; 2]; names.len()],
            names: names.iter().map(|n| (*n).to_owned()).collect(),
        }
    }

    #[test]
    fn a_part_hangs_under_a_bone_and_one_clip_moves_both() {
        let g = rigged_triangle();
        let mut scene = Scene::new();
        let hull = scene
            .add_model(&input("Hull", &g, &[], None))
            .expect("hull");
        assert!(hull.skinned);
        assert_eq!(hull.bones.len(), 3);
        let arm = hull.bones["Arm"];
        let part = scene
            .add_model(&input("Part", &g, &[], Some(arm)))
            .expect("part");
        assert_eq!(part.group, 6);
        let (a, b) = (clip(&["Root", "Arm", "Nowhere"]), clip(&["Hand"]));
        scene
            .add_clip("idle", &[(&a, &hull.bones), (&b, &part.bones)])
            .expect("clip");
        // A clip without a usable track is an error.
        let c = clip(&["Nothing"]);
        assert!(scene.add_clip("x", &[(&c, &hull.bones)]).is_err());
        let glb = scene.finish(&[hull.group]).expect("glb");
        let json_len = u32::from_le_bytes(glb[12..16].try_into().expect("4")) as usize;
        let doc: serde_json::Value =
            serde_json::from_slice(&glb[20..20 + json_len]).expect("a JSON document");
        let names: Vec<&str> = doc["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .map(|n| n["name"].as_str().unwrap_or(""))
            .collect();
        assert_eq!(&names[..4], ["Hull", "Skeleton", "Root", "Arm"]);
        assert!(
            doc["skins"]
                .as_array()
                .is_some_and(|s| s[0]["name"] == "Hull")
        );
        let text = String::from_utf8_lossy(&glb[20..20 + json_len]).into_owned();
        assert!(
            text.contains(r#""skins":[{"name":"Hull""#)
                && text.contains(r#""name":"Part","inverseBindMatrices""#)
        );
        assert_eq!(text.matches(r#""skin":"#).count(), 2);
        // The hull's group lists its skeleton and its mesh; the Arm bone lists the part.
        let arm_json = text
            .match_indices(r#"{"name":"Arm""#)
            .next()
            .expect("arm")
            .0;
        let arm_text = &text[arm_json..arm_json + 400];
        assert!(arm_text.starts_with(r#"{"name":"Arm","translation":["#));
        // The Arm bone lists its own child Hand first, then the part.
        let hand = hull.bones["Hand"];
        assert!(
            arm_text.contains(&format!(r#""children":[{},{}]"#, hand, part.group))
                || arm_text.contains(&format!(r#""children":[{}]"#, part.group))
        );
        assert!(text.contains(r#""name":"idle""#));
        // Three bones animated, two paths each.
        assert_eq!(text.matches(r#""target":{"node":"#).count(), 6);
        assert_eq!(text.matches(r#""path":"translation""#).count(), 3);
        assert!(text.contains(r#""JOINTS_0":"#));
    }

    #[test]
    fn a_model_without_triangles_is_an_error() {
        let g = Geometry {
            vertex_data: Vec::new(),
            stride: 0,
            indices: Vec::new(),
            tail_block: 0,
            tail: Vec::new(),
        };
        let mut scene = Scene::new();
        assert!(scene.add_model(&input("x", &g, &[], None)).is_err());
        // A parent that does not exist is an error.
        let g = quad();
        assert!(scene.add_model(&input("y", &g, &[], Some(99))).is_err());
    }
}
