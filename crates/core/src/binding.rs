//! Texture binding of model elements in the 32-bit object image (client 7.0 and client 1.1).
//!
//! A Geometry object (`X.(Geometry).xdb`) carries `modelElements`; every element has a LOD list
//! (index and vertex ranges) and a material whose `diffuseTexture` is a pointer to a Texture
//! object. The pointers are resolved with the pointer-fix table (see `docs/formats/pack-fixes.md`
//! and `docs/formats/model-binding.md`). Status: draft. Client 7.0 was checked on `Warlock` and `ArchdemonMage`; the client 1.1
//! offsets come from two independent sources (see the document).

use std::collections::HashMap;

use crate::db32::Database32;
use crate::error::{Error, Result};
use crate::fixes::PackFix;
use crate::limits::Limits;
use crate::material::FixIndex;

/// Byte size of one `Lod` entry in the 7.0, 1.1, 3.0 and 5.0 layouts.
const LOD_SIZE: u64 = 20;

/// Byte size of one `Lod` entry in the Cloud Pirates layout (no leading word).
const LOD_SIZE_CP: u64 = 16;

/// Which record lies behind `material.params` of an element, and which reader decodes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamsKind {
    /// The 1.1 family record ([`crate::material::parse_common_material_v11`]).
    V11,
    /// The 7.0 record ([`crate::material::parse_common_material`]).
    V70,
    /// The Cloud Pirates records: the struct tag at the head of the record picks the layout
    /// ([`crate::material::parse_material_params_cp`]).
    CloudPirates,
}

/// Where the fields of a `Geometry` record and of its `ModelElement` entries lie.
///
/// All offsets are in bytes; `lods_at`, `lod_fields` and the material offsets are relative to
/// the element (`lod_fields` to the `Lod` entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementLayout {
    /// Geometry head: begin of the `modelElements` array triple (byte size follows at +4).
    pub elements_at: u64,
    /// Byte size of one `ModelElement`.
    pub element_size: u64,
    /// Element: `name` string.
    pub name_at: u64,
    /// Element: `lods` array triple.
    pub lods_at: u64,
    /// Byte size of one `Lod` entry.
    pub lod_size: u64,
    /// `Lod`: offsets of index begin, index end, vertex begin, vertex end.
    pub lod_fields: [u64; 4],
    /// Element: `material.diffuseTexture` pointer.
    pub diffuse_at: u64,
    /// Element: `material.params` pointer to the material record, when that record is known
    /// for the layout.
    pub params_at: Option<u64>,
    /// Which material record `params_at` points to.
    pub params_kind: Option<ParamsKind>,
    /// Element: `material.name` string; `None` where the layout has no such field.
    pub material_name_at: Option<u64>,
}

impl ElementLayout {
    /// Clients 2.0–4.0.x (`V3_0`/`V4_0` structs): the 1.1 field offsets with `ModelElement`
    /// grown to 128 bytes by the `linkedElements` list.
    pub const CLIENT_3_0: Self = Self {
        elements_at: 180,
        element_size: 128,
        name_at: 20,
        lods_at: 96,
        lod_size: LOD_SIZE,
        lod_fields: [16, 12, 8, 4],
        diffuse_at: 84,
        params_at: Some(80),
        params_kind: Some(ParamsKind::V11),
        material_name_at: None,
    };

    /// Client 5.0.x: the Client30 element layouts with the `Geometry` head one 8-byte field
    /// shorter (`modelElements` at +172; verified on the fix offsets of a real record).
    pub const CLIENT_5_0: Self = Self {
        elements_at: 172,
        element_size: 128,
        name_at: 20,
        lods_at: 96,
        lod_size: LOD_SIZE,
        lod_fields: [16, 12, 8, 4],
        diffuse_at: 84,
        params_at: Some(80),
        params_kind: Some(ParamsKind::V11),
        material_name_at: None,
    };

    /// Client 7.0 (`V7_0_00_76` structs): element 120 bytes.
    pub const V7_0: Self = Self {
        elements_at: 228,
        element_size: 120,
        name_at: 88,
        lods_at: 20,
        lod_size: LOD_SIZE,
        lod_fields: [4, 8, 12, 16],
        diffuse_at: 44,
        params_at: Some(52),
        params_kind: Some(ParamsKind::V70),
        material_name_at: None,
    };

    /// Client 1.1 (`V1_1_02_0` structs): element 112 bytes. A `Lod` stores vertex end, vertex
    /// begin, index end and index begin in that order.
    pub const CLIENT_1_1: Self = Self {
        elements_at: 180,
        element_size: 112,
        name_at: 20,
        lods_at: 96,
        lod_size: LOD_SIZE,
        lod_fields: [16, 12, 8, 4],
        diffuse_at: 84,
        params_at: Some(80),
        params_kind: Some(ParamsKind::V11),
        material_name_at: None,
    };

    /// Cloud Pirates (1.1.5, 1.1.7, 1.2.3): `Geometry` 388 bytes with the node table at +184 and
    /// the elements at +220; element 112 bytes with a 16-byte `Lod` (index begin, index end,
    /// vertex begin, vertex end) and two strings: the material name and the element name. The
    /// element name is the group key of the `GeometryPreset` material overrides of a ship part.
    /// Checked on the three client databases (1 408 + 1 772 + 1 770 Geometry records).
    pub const CLOUD_PIRATES: Self = Self {
        elements_at: 220,
        element_size: 112,
        name_at: 80,
        lods_at: 16,
        lod_size: LOD_SIZE_CP,
        lod_fields: [0, 4, 8, 12],
        diffuse_at: 36,
        params_at: Some(44),
        params_kind: Some(ParamsKind::CloudPirates),
        material_name_at: Some(68),
    };

    /// The layout for a database of the given family; unknown families use 7.0.
    #[must_use]
    pub fn for_family(family: crate::version::Family) -> Self {
        match family {
            crate::version::Family::Client11 => Self::CLIENT_1_1,
            crate::version::Family::Client30 => Self::CLIENT_3_0,
            crate::version::Family::Client50 => Self::CLIENT_5_0,
            crate::version::Family::CloudPirates => Self::CLOUD_PIRATES,
            crate::version::Family::Other => Self::V7_0,
        }
    }
}

/// How many `Geometry` resources [`detect_layout`] tries.
const DETECT_SAMPLE: usize = 300;

/// The record layout that reads this database best, and its name.
///
/// Neighbouring client builds mostly share their records but each has its own version id, so a
/// build that is not in the registry is recognised by its data: every known layout reads a
/// sample of the `Geometry` objects, and elements with sane ranges and a diffuse texture count.
/// The layout of `family` stays unless another one reads clearly (more than a tenth) more.
#[must_use]
pub fn detect_layout(
    family: crate::version::Family,
    db: &Database32,
    payload: &[u8],
    fixes: &[PackFix],
    limits: &Limits,
) -> (ElementLayout, &'static str) {
    let preferred = ElementLayout::for_family(family);
    let known = [
        (ElementLayout::CLIENT_1_1, "1.0-2.0.01"),
        (ElementLayout::CLIENT_3_0, "2.0.4-4.0"),
        (ElementLayout::CLIENT_5_0, "5.0-6.0"),
        (ElementLayout::V7_0, "7.0-11.0"),
        (ElementLayout::CLOUD_PIRATES, "Cloud Pirates"),
    ];
    let mut best = known
        .iter()
        .find(|k| k.0 == preferred)
        .copied()
        .unwrap_or((preferred, "7.0-11.0"));
    if fixes.len() as u64 > limits.max_fixes {
        return best;
    }
    let index = FixIndex::new(fixes);
    let names: HashMap<u64, &str> = db
        .files
        .iter()
        .map(|f| (f.db_id, f.name.as_str()))
        .collect();
    let roots: Vec<u64> = db
        .files
        .iter()
        .filter(|f| f.name.ends_with("(Geometry).xdb"))
        .map(|f| f.db_id)
        .collect();
    let step = (roots.len() / DETECT_SAMPLE).max(1);
    let score = |layout: &ElementLayout| -> usize {
        roots
            .iter()
            .step_by(step)
            .filter_map(|&root| read_geometry_with(layout, db, payload, &index, &names, root).ok())
            .flatten()
            .filter(|e| {
                e.index_end > e.index_begin
                    && e.vertex_end > e.vertex_begin
                    && e.diffuse
                        .as_deref()
                        .is_some_and(|d| d.ends_with("(texture).xdb"))
            })
            .count()
    };
    let own = score(&best.0);
    let mut top = own + own / 10;
    for candidate in known {
        let found = score(&candidate.0);
        if found > top {
            (best, top) = (candidate, found);
        }
    }
    best
}

/// Which elements make one look of a model that carries every variant at once: of the names
/// `part_N` only `part_0` stays when it exists, and the `skull`, `skeleton` and `hair_special`
/// states go when there is a `body_0`. A rule from the names, not the game's dressing data.
#[must_use]
pub fn default_look(names: &[&str]) -> Vec<bool> {
    let has = |n: &str| names.contains(&n);
    names
        .iter()
        .map(|name| {
            if has("body_0") && matches!(*name, "skull" | "skeleton" | "hair_special") {
                return false;
            }
            match name.rsplit_once('_') {
                Some((part, n)) if n.parse::<u32>().is_ok_and(|n| n > 0) => {
                    !has(&format!("{part}_0"))
                }
                _ => true,
            }
        })
        .collect()
}

/// More elements than this in one model are treated as corrupted input.
const MAX_ELEMENTS: u64 = 4096;

/// One model element: its index and vertex range in LOD 0 and the diffuse texture resource.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementBinding {
    /// Name of the element, such as `hair_3`; empty when it cannot be read.
    pub name: String,
    /// Name of the material of the element, such as `initialShadingGroup`; empty where the
    /// layout has no such field or the string cannot be read.
    pub material: String,
    /// First index of the element in the index buffer.
    pub index_begin: u32,
    /// One past the last index.
    pub index_end: u32,
    /// First vertex of the element in the vertex buffer.
    pub vertex_begin: u32,
    /// One past the last vertex.
    pub vertex_end: u32,
    /// Lower-case resource name of the diffuse texture (`…(Texture).xdb`), when the element has one.
    pub diffuse: Option<String>,
    /// Further material textures and scalars of the element, when its `params` record is readable.
    pub params: Option<ElementParams>,
}

/// Material parameters of one element (`CommonMaterialParams`, see `docs/formats/common-material.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct ElementParams {
    /// Bump (normal) texture resource name.
    pub bump: Option<String>,
    /// Effect mask texture resource name.
    pub effect_mask: Option<String>,
    /// Environment reflection texture resource name.
    pub env_reflection: Option<String>,
    /// Environment specular (contour) texture resource name.
    pub env_specular: Option<String>,
    /// Shininess exponent.
    pub shininess: f32,
    /// Specular intensity.
    pub specular_intensity: f32,
    /// Damage texture resource name (Cloud Pirates `SoloShipsCommonMaterialParams`).
    pub damage: Option<String>,
    /// Damage mask texture resource name (Cloud Pirates).
    pub damage_mask: Option<String>,
    /// Colour mask texture resource name, the mask the `GeometryPreset` tints go through
    /// (Cloud Pirates).
    pub color_mask: Option<String>,
}

fn word(payload: &[u8], at: u64) -> Option<u32> {
    let at = usize::try_from(at).ok()?;
    let b = payload.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(b.try_into().ok()?))
}

/// Reads the element bindings of one Geometry object of a 7.0 database.
///
/// See [`read_geometry_with`].
///
/// # Errors
/// Returns an error when the element count is not plausible.
pub fn read_geometry(
    db: &Database32,
    payload: &[u8],
    fixes: &FixIndex,
    names: &HashMap<u64, &str>,
    root: u64,
) -> Result<Vec<ElementBinding>> {
    read_geometry_with(&ElementLayout::V7_0, db, payload, fixes, names, root)
}

/// Reads the element bindings of one Geometry object at data-block offset `root`.
///
/// Returns an empty list when the object has no elements or the fix table does not describe them.
///
/// # Errors
/// Returns an error when the element count is not plausible.
pub fn read_geometry_with(
    layout: &ElementLayout,
    db: &Database32,
    payload: &[u8],
    fixes: &FixIndex,
    names: &HashMap<u64, &str>,
    root: u64,
) -> Result<Vec<ElementBinding>> {
    let data = db.data.start as u64;
    let rd = |off: u64| word(payload, data.checked_add(off)?);
    let (Some(at), Some(bytes)) = (
        root.checked_add(layout.elements_at),
        root.checked_add(layout.elements_at + 4),
    ) else {
        return Ok(Vec::new());
    };
    let (Some(fix), Some(bytes)) = (fixes.get(at), rd(bytes)) else {
        return Ok(Vec::new());
    };
    let bytes = u64::from(bytes);
    if bytes % layout.element_size != 0 || bytes / layout.element_size > MAX_ELEMENTS {
        return Err(Error::format(format!(
            "model element array size is not plausible (bytes={bytes}, elem={})",
            layout.element_size
        )));
    }
    let base = u64::from(fix.value);
    let mut out = Vec::new();
    for i in 0..bytes / layout.element_size {
        let Some(e) = i
            .checked_mul(layout.element_size)
            .and_then(|o| base.checked_add(o))
        else {
            break;
        };
        let text_at = |field: u64| -> Option<String> {
            let fix = fixes.get(field)?;
            let len = rd(field + 4)?;
            let start = usize::try_from(data.checked_add(u64::from(fix.value))?).ok()?;
            let len = usize::try_from(len).ok().filter(|&n| n <= 256)?;
            let raw = payload.get(start..start.checked_add(len)?)?;
            let raw = raw.split(|&c| c == 0).next()?;
            Some(String::from_utf8_lossy(raw).into_owned())
        };
        let name = text_at(e + layout.name_at).unwrap_or_default();
        let material = layout
            .material_name_at
            .and_then(|at| text_at(e + at))
            .unwrap_or_default();
        let mut b = ElementBinding {
            name,
            material,
            index_begin: 0,
            index_end: 0,
            vertex_begin: 0,
            vertex_end: 0,
            diffuse: None,
            params: None,
        };
        if let (Some(lods), Some(lod_bytes)) =
            (fixes.get(e + layout.lods_at), rd(e + layout.lods_at + 4))
            && u64::from(lod_bytes) >= layout.lod_size
        {
            let l = u64::from(lods.value);
            let [f0, f1, f2, f3] = layout.lod_fields;
            if let (Some(a), Some(z), Some(va), Some(vz)) =
                (rd(l + f0), rd(l + f1), rd(l + f2), rd(l + f3))
            {
                (b.index_begin, b.index_end, b.vertex_begin, b.vertex_end) = (a, z, va, vz);
            }
        }
        if let Some(d) = fixes.get(e + layout.diffuse_at)
            && d.tag == 0
        {
            b.diffuse = names
                .get(&u64::from(d.value))
                .map(|n| n.to_ascii_lowercase());
        }
        if let (Some(params_at), Some(kind)) = (layout.params_at, layout.params_kind)
            && let Some(p) = fixes.get(e + params_at)
            && p.tag == 0
            && let Some(block) = payload.get(db.data.clone())
        {
            let at = u64::from(p.value);
            let parsed = match kind {
                ParamsKind::V11 => crate::material::parse_common_material_v11(block, fixes, at)
                    .ok()
                    .map(|m| cp_of(&m)),
                ParamsKind::V70 => crate::material::parse_common_material(block, fixes, at)
                    .ok()
                    .map(|m| cp_of(&m)),
                ParamsKind::CloudPirates => struct_name_at(db, fixes, at).and_then(|s| {
                    crate::material::parse_material_params_cp(block, fixes, at, s).ok()
                }),
            };
            if let Some(m) = parsed {
                let name = |v: Option<u32>| {
                    v.and_then(|id| names.get(&u64::from(id)))
                        .map(|n| n.to_ascii_lowercase())
                };
                b.params = Some(ElementParams {
                    bump: name(m.bump_texture),
                    effect_mask: name(m.effect_mask_texture),
                    env_reflection: name(m.env_reflection_texture),
                    env_specular: name(m.env_specular_texture),
                    shininess: m.shininess,
                    specular_intensity: m.specular_intensity,
                    damage: name(m.damage_texture),
                    damage_mask: name(m.damage_mask_texture),
                    color_mask: name(m.color_mask_texture),
                });
            }
        }
        out.push(b);
    }
    Ok(out)
}

/// Struct name of the object at data-block offset `at`, from the type tag on its head
/// (tags 2 and 3 carry the index into the struct table).
fn struct_name_at<'a>(db: &'a Database32, fixes: &FixIndex, at: u64) -> Option<&'a str> {
    let f = fixes.get(at)?;
    if !matches!(f.tag, 2 | 3) {
        return None;
    }
    db.structs.get(f.value as usize).map(String::as_str)
}

/// The 7.0 and 1.1 records expressed in the material fields the element binding carries.
fn cp_of(m: &crate::material::CommonMaterialParams) -> crate::material::MaterialParams {
    crate::material::MaterialParams {
        bump_texture: m.bump_texture,
        effect_mask_texture: m.effect_mask_texture,
        env_reflection_texture: m.env_reflection_texture,
        env_specular_texture: m.env_specular_texture,
        damage_texture: None,
        damage_mask_texture: None,
        color_mask_texture: None,
        shininess: m.shininess,
        specular_intensity: m.specular_intensity,
    }
}

/// Element bindings of every Geometry resource of a 7.0 pack.
///
/// See [`all_geometries_with`].
///
/// # Errors
/// Returns an error when the pointer-fix table is larger than the limit.
pub fn all_geometries(
    db: &Database32,
    payload: &[u8],
    fixes: &[PackFix],
    limits: &Limits,
) -> Result<HashMap<String, Vec<ElementBinding>>> {
    all_geometries_with(&ElementLayout::V7_0, db, payload, fixes, limits)
}

/// Element bindings of every Geometry resource of the pack, keyed by lower-case resource name
/// (`…(Geometry).xdb`). Geometry objects that cannot be read are skipped.
///
/// # Errors
/// Returns an error when the pointer-fix table is larger than the limit.
pub fn all_geometries_with(
    layout: &ElementLayout,
    db: &Database32,
    payload: &[u8],
    fixes: &[PackFix],
    limits: &Limits,
) -> Result<HashMap<String, Vec<ElementBinding>>> {
    if fixes.len() as u64 > limits.max_fixes {
        return Err(Error::limit("pack fix count exceeds the limit"));
    }
    let index = FixIndex::new(fixes);
    let names: HashMap<u64, &str> = db
        .files
        .iter()
        .map(|f| (f.db_id, f.name.as_str()))
        .collect();
    let mut out = HashMap::new();
    for f in &db.files {
        if !f.name.ends_with("(Geometry).xdb") {
            continue;
        }
        if let Ok(list) = read_geometry_with(layout, db, payload, &index, &names, f.db_id)
            && !list.is_empty()
        {
            out.insert(f.name.to_ascii_lowercase(), list);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_look_keeps_one_variant_of_each_part() {
        let names = [
            "hair_0",
            "hair_1",
            "body_0",
            "skull",
            "tail_2",
            "cloak_lower",
            "",
        ];
        assert_eq!(
            default_look(&names),
            [true, false, true, false, true, true, true]
        );
    }
    use crate::db::DbFile;

    fn put(buf: &mut [u8], at: usize, v: u32) {
        buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// Image with a Geometry at 0 (one element at 400, one lod at 600) and a Texture at 800.
    fn synthetic() -> (Database32, Vec<u8>, Vec<PackFix>) {
        let mut d = vec![0u8; 1000];
        put(&mut d, 232, 120);
        put(&mut d, 400 + 24, 20);
        put(&mut d, 600 + 4, 3);
        put(&mut d, 600 + 8, 30);
        put(&mut d, 600 + 12, 1);
        put(&mut d, 600 + 16, 11);
        let fix = |offset, tag, value| PackFix { offset, tag, value };
        let fixes = vec![
            fix(228, 1, 400),
            fix(400 + 20, 1, 600),
            fix(400 + 44, 0, 800),
        ];
        let db = Database32 {
            structs: Vec::new(),
            files: vec![
                DbFile {
                    name: "A/B.(Geometry).xdb".into(),
                    db_id: 0,
                },
                DbFile {
                    name: "A/Skin.(Texture).xdb".into(),
                    db_id: 800,
                },
            ],
            data: 0..1000,
            is_7_0: false,
        };
        (db, d, fixes)
    }

    #[test]
    fn element_ranges_and_texture_are_read() {
        let (db, d, fixes) = synthetic();
        let all = all_geometries(&db, &d, &fixes, &Limits::default()).unwrap();
        let g = &all["a/b.(geometry).xdb"];
        assert_eq!(g.len(), 1);
        assert_eq!(
            (
                g[0].index_begin,
                g[0].index_end,
                g[0].vertex_begin,
                g[0].vertex_end
            ),
            (3, 30, 1, 11)
        );
        assert_eq!(g[0].diffuse.as_deref(), Some("a/skin.(texture).xdb"));
    }

    #[test]
    fn element_params_are_read_through_their_pointers() {
        let (db, mut d, mut fixes) = synthetic();
        d.resize(1300, 0);
        // `params` record at 900: effect mask pointer at +40 -> texture at 800, shininess 25.
        let db = Database32 {
            data: 0..1300,
            is_7_0: false,
            ..db
        };
        d[900 + 64..900 + 68].copy_from_slice(&25f32.to_le_bytes());
        fixes.push(PackFix {
            offset: 400 + 52,
            tag: 0,
            value: 900,
        });
        fixes.push(PackFix {
            offset: 900 + 40,
            tag: 0,
            value: 800,
        });
        let all = all_geometries(&db, &d, &fixes, &Limits::default()).unwrap();
        let p = all["a/b.(geometry).xdb"][0].params.clone().expect("params");
        assert_eq!(p.effect_mask.as_deref(), Some("a/skin.(texture).xdb"));
        assert_eq!((p.bump, p.shininess), (None, 25.0));
    }

    /// Client 1.1 image: Geometry at 0 (elements at 400), one lod at 600, a Texture at 800.
    fn synthetic_client_1_1() -> (Database32, Vec<u8>, Vec<PackFix>) {
        let mut d = vec![0u8; 1000];
        put(&mut d, 184, 112);
        put(&mut d, 400 + 100, 20);
        // Lod: vertex end, vertex begin, index end, index begin.
        put(&mut d, 600 + 4, 11);
        put(&mut d, 600 + 8, 1);
        put(&mut d, 600 + 12, 30);
        put(&mut d, 600 + 16, 3);
        let fix = |offset, tag, value| PackFix { offset, tag, value };
        let fixes = vec![
            fix(180, 1, 400),
            fix(400 + 96, 1, 600),
            fix(400 + 84, 0, 800),
        ];
        let (db, _, _) = synthetic();
        (db, d, fixes)
    }

    #[test]
    fn client_1_1_layout_reads_ranges_in_its_own_field_order() {
        let (db, d, fixes) = synthetic_client_1_1();
        let all = all_geometries_with(
            &ElementLayout::CLIENT_1_1,
            &db,
            &d,
            &fixes,
            &Limits::default(),
        )
        .unwrap();
        let g = &all["a/b.(geometry).xdb"];
        assert_eq!(g.len(), 1);
        assert_eq!(
            (
                g[0].index_begin,
                g[0].index_end,
                g[0].vertex_begin,
                g[0].vertex_end
            ),
            (3, 30, 1, 11)
        );
        assert_eq!(g[0].diffuse.as_deref(), Some("a/skin.(texture).xdb"));
        assert!(g[0].params.is_none());
        // The 7.0 reader finds nothing in a client 1.1 image.
        assert!(
            all_geometries(&db, &d, &fixes, &Limits::default())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn layout_follows_the_family() {
        use crate::version::Family;
        assert_eq!(
            ElementLayout::for_family(Family::Client11),
            ElementLayout::CLIENT_1_1
        );
        assert_eq!(
            ElementLayout::for_family(Family::Other),
            ElementLayout::V7_0
        );
        assert_eq!(
            ElementLayout::for_family(Family::CloudPirates),
            ElementLayout::CLOUD_PIRATES
        );
    }

    #[test]
    fn layout_is_found_from_the_data_when_the_id_is_unknown() {
        use crate::version::Family;
        let (mut db, payload, fixes) = synthetic_client_1_1();
        for f in &mut db.files {
            if f.db_id == 0 {
                f.name = "a.(Geometry).xdb".to_owned();
            }
        }
        let limits = Limits::default();
        let (layout, name) = detect_layout(Family::Other, &db, &payload, &fixes, &limits);
        assert_eq!((layout, name), (ElementLayout::CLIENT_1_1, "1.0-2.0.01"));
        // Nothing to go by: the family of the id stays.
        db.files.clear();
        let (layout, _) = detect_layout(Family::Client50, &db, &payload, &fixes, &limits);
        assert_eq!(layout, ElementLayout::CLIENT_5_0);
    }

    /// Cloud Pirates image: Geometry at 0 (one element at 400), one 16-byte lod at 600, a Texture
    /// at 800 and a `SoloShipsCommonMaterialParams` record at 900 (struct index 5).
    fn synthetic_cloud_pirates() -> (Database32, Vec<u8>, Vec<PackFix>) {
        let mut d = vec![0u8; 2000];
        put(&mut d, 224, 112);
        put(&mut d, 400 + 20, 16);
        // Lod: index begin, index end, vertex begin, vertex end.
        put(&mut d, 600, 0);
        put(&mut d, 604, 4209);
        put(&mut d, 608, 0);
        put(&mut d, 612, 1813);
        // Strings of the element: material name and element name (length at +4 of the field).
        put(&mut d, 400 + 72, 3);
        d[1000..1004].copy_from_slice(b"mat\0");
        put(&mut d, 400 + 84, 4);
        d[1004..1009].copy_from_slice(b"Base\0");
        d[900 + 108..900 + 112].copy_from_slice(&60f32.to_le_bytes());
        let fix = |offset, tag, value| PackFix { offset, tag, value };
        let fixes = vec![
            fix(220, 1, 400),
            fix(400 + 16, 1, 600),
            fix(400 + 36, 0, 800),
            fix(400 + 44, 0, 900),
            fix(400 + 68, 1, 1000),
            fix(400 + 80, 1, 1004),
            fix(900, 3, 5),
            fix(900 + 28, 0, 800),
            fix(900 + 64, 0, 800),
        ];
        let db = Database32 {
            structs: (0..5)
                .map(|_| "x".to_owned())
                .chain(["SoloShipsCommonMaterialParams".to_owned()])
                .collect(),
            files: vec![
                DbFile {
                    name: "A/B.(Geometry).xdb".into(),
                    db_id: 0,
                },
                DbFile {
                    name: "A/Skin.(Texture).xdb".into(),
                    db_id: 800,
                },
            ],
            data: 0..2000,
            is_7_0: false,
        };
        (db, d, fixes)
    }

    #[test]
    fn cloud_pirates_layout_reads_lods_names_and_ship_material() {
        let (db, d, fixes) = synthetic_cloud_pirates();
        let all = all_geometries_with(
            &ElementLayout::CLOUD_PIRATES,
            &db,
            &d,
            &fixes,
            &Limits::default(),
        )
        .unwrap();
        let g = &all["a/b.(geometry).xdb"];
        assert_eq!(g.len(), 1);
        assert_eq!(
            (
                g[0].index_begin,
                g[0].index_end,
                g[0].vertex_begin,
                g[0].vertex_end
            ),
            (0, 4209, 0, 1813)
        );
        assert_eq!(g[0].name, "Base");
        assert_eq!(g[0].material, "mat");
        assert_eq!(g[0].diffuse.as_deref(), Some("a/skin.(texture).xdb"));
        let p = g[0].params.as_ref().expect("params");
        assert_eq!(p.bump.as_deref(), Some("a/skin.(texture).xdb"));
        assert_eq!(p.effect_mask.as_deref(), Some("a/skin.(texture).xdb"));
        assert_eq!(p.shininess, 60.0);
        assert!(p.damage.is_none() && p.damage_mask.is_none() && p.color_mask.is_none());
        // The 7.0 reader finds nothing in a Cloud Pirates image.
        assert!(
            all_geometries(&db, &d, &fixes, &Limits::default())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn cloud_pirates_truncated_image_and_bad_sizes_never_panic() {
        let (db, d, fixes) = synthetic_cloud_pirates();
        for cut in 0..d.len() {
            let _ = all_geometries_with(
                &ElementLayout::CLOUD_PIRATES,
                &db,
                &d[..cut],
                &fixes,
                &Limits::default(),
            );
        }
        let mut bad = d.clone();
        put(&mut bad, 224, 113);
        assert!(
            all_geometries_with(
                &ElementLayout::CLOUD_PIRATES,
                &db,
                &bad,
                &fixes,
                &Limits::default()
            )
            .unwrap()
            .is_empty()
        );
        // A params pointer to a record of another struct leaves the params unread.
        let mut other = fixes.clone();
        other[6].value = 2;
        let all = all_geometries_with(
            &ElementLayout::CLOUD_PIRATES,
            &db,
            &d,
            &other,
            &Limits::default(),
        )
        .unwrap();
        assert!(all["a/b.(geometry).xdb"][0].params.is_none());
    }

    #[test]
    fn client_1_1_truncated_image_and_bad_sizes_never_panic() {
        let (db, d, fixes) = synthetic_client_1_1();
        for cut in 0..d.len() {
            let _ = all_geometries_with(
                &ElementLayout::CLIENT_1_1,
                &db,
                &d[..cut],
                &fixes,
                &Limits::default(),
            );
        }
        let mut bad = d.clone();
        put(&mut bad, 184, 113);
        assert!(
            all_geometries_with(
                &ElementLayout::CLIENT_1_1,
                &db,
                &bad,
                &fixes,
                &Limits::default()
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn missing_fix_gives_an_element_without_texture() {
        let (db, d, mut fixes) = synthetic();
        fixes.pop();
        let all = all_geometries(&db, &d, &fixes, &Limits::default()).unwrap();
        assert_eq!(all["a/b.(geometry).xdb"][0].diffuse, None);
    }

    #[test]
    fn truncated_image_and_bad_sizes_never_panic() {
        let (db, d, fixes) = synthetic();
        for cut in 0..d.len() {
            let _ = all_geometries(&db, &d[..cut], &fixes, &Limits::default());
        }
        let mut bad = d.clone();
        put(&mut bad, 232, 121);
        assert!(
            all_geometries(&db, &bad, &fixes, &Limits::default())
                .unwrap()
                .is_empty()
        );
        put(&mut bad, 232, 120 * 5000);
        assert!(
            all_geometries(&db, &bad, &fixes, &Limits::default())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_pointer_outside_the_image_is_ignored() {
        let (db, d, mut fixes) = synthetic();
        fixes[1].value = u32::MAX;
        fixes[2].value = u32::MAX;
        let all = all_geometries(&db, &d, &fixes, &Limits::default()).unwrap();
        let e = &all["a/b.(geometry).xdb"][0];
        assert_eq!((e.index_end, e.diffuse.clone()), (0, None));
    }
}

#[cfg(test)]
mod probe_params {
    //! One-off probe (ignored): element material params of a real 1.1 model.
    use super::*;
    use crate::fixes;
    use std::io::Read;

    #[test]
    #[ignore]
    fn params_of_real_model() {
        let path = std::env::var("PROBE_PACK")
            .unwrap_or_else(|_| "C:/Users/DarkyAndSparky/Downloads/BUILDS/adv-output/run-clients-2026-12/1.1.04.28-bin/Bin/pack.bin".to_owned());
        let raw = std::fs::read(path).expect("read");
        let limits = Limits::default();
        let payload = if raw.starts_with(&[0x78]) {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(raw.as_slice())
                .take(limits.max_entry_size + 1)
                .read_to_end(&mut out)
                .expect("inflate");
            out
        } else {
            raw
        };
        let db = crate::db32::parse(&payload, &limits).expect("db");
        let fx = fixes::parse_fixes(&payload, db.data.end, &limits).expect("fixes");
        let index = FixIndex::new(&fx);
        let names: std::collections::HashMap<u64, &str> = db
            .files
            .iter()
            .map(|f| (f.db_id, f.name.as_str()))
            .collect();
        let layout = ElementLayout::for_family(crate::version::Family::Client11);
        let mut shown = 0;
        for f in &db.files {
            if !f.name.ends_with("(Geometry).xdb") {
                continue;
            }
            if let Ok(list) = read_geometry_with(&layout, &db, &payload, &index, &names, f.db_id)
                && !list.is_empty()
            {
                // raw bytes at the element 0 `+80` pointer target: the candidate params record
                if let Some(base) = index.get(f.db_id + 180).map(|x| x.value as u64)
                    && let Some(efix) = index.get(base + 80)
                {
                    let start = (db.data.start as u64 + u64::from(efix.value)) as usize;
                    if (start as u64) + 96 <= payload.len() as u64 {
                        let hex: String = payload[start..start + 96]
                            .iter()
                            .map(|b| format!("{b:02x} "))
                            .collect();
                        eprintln!("{} elem0 params@{}: {}", f.name, efix.value, hex);
                    }
                }
                for e in &list {
                    if let Some(p) = &e.params
                        && p.effect_mask.as_deref().is_some_and(|n| !n.is_empty())
                    {
                        eprintln!(
                            "{} [{}]: effect={:?}",
                            f.name,
                            e.name,
                            p.effect_mask.as_deref().unwrap_or("")
                        );
                        shown += 1;
                    }
                }
            }
            if shown > 6 {
                break;
            }
        }
        eprintln!("params shown: {shown}");
    }
}
