//! `Geometry` record of the 7.0 database: boxes, joints, model elements, LODs and diffuse textures.
//!
//! Offsets are those of `V7_0_00_76` in the p0pmann fork of EditorTools (MIT; no code copied),
//! compared with server `.xdb` files. See `docs/formats/bin-db.md`.

use crate::db32::Database32;
use crate::material::FixIndex;

const MAX_ITEMS: usize = 100_000;

/// Box as center and extents.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Aabb {
    pub center: [f32; 3],
    pub extents: [f32; 3],
}

/// A skeleton joint.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Joint {
    pub id: i32,
    pub name: String,
    pub scale: f32,
}

/// Index and vertex ranges of one level of detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Lod {
    pub index: (i32, i32),
    pub vertex: (i32, i32),
}

/// A part of the model.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Element {
    pub name: String,
    pub material_name: String,
    /// Database id of the diffuse texture.
    pub diffuse: Option<u64>,
    /// `None` when the list holds a size but no pointer, as seen in some effect models.
    pub lods: Option<Vec<Lod>>,
}

/// The decoded record.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Geometry70 {
    pub aabb: Aabb,
    pub geometry_box: Aabb,
    pub joints: Vec<Joint>,
    pub elements: Vec<Element>,
}

pub(crate) struct Image<'a> {
    pub(crate) data: &'a [u8],
    pub(crate) fixes: &'a FixIndex,
}

impl Image<'_> {
    fn word(&self, at: u64) -> Option<[u8; 4]> {
        let at = usize::try_from(at).ok()?;
        self.data.get(at..at.checked_add(4)?)?.try_into().ok()
    }

    pub(crate) fn int(&self, at: u64) -> Option<i32> {
        self.word(at).map(i32::from_le_bytes)
    }

    pub(crate) fn float(&self, at: u64) -> Option<f32> {
        self.word(at).map(f32::from_le_bytes)
    }

    fn aabb(&self, at: u64) -> Option<Aabb> {
        let v = |i: u64| self.float(at.checked_add(i * 4)?);
        Some(Aabb {
            center: [v(0)?, v(1)?, v(2)?],
            extents: [v(3)?, v(4)?, v(5)?],
        })
    }

    /// Start offsets of the entries of the vector at `at` (pointer, byte size).
    pub(crate) fn items(&self, at: u64, stride: u64) -> Option<Vec<u64>> {
        let size = u64::try_from(self.int(at.checked_add(4)?)?).ok()?;
        if size == 0 {
            return Some(Vec::new());
        }
        let start = u64::from(self.fixes.get(at)?.value);
        let end = start.checked_add(size)?;
        let count = usize::try_from(size / stride).ok()?;
        if size % stride != 0 || count > MAX_ITEMS || end > self.data.len() as u64 {
            return None;
        }
        Some((0..count as u64).map(|i| start + i * stride).collect())
    }

    pub(crate) fn text(&self, at: u64) -> Option<String> {
        let bytes = self.items(at, 1)?;
        let Some(&first) = bytes.first() else {
            return Some(String::new());
        };
        let start = usize::try_from(first).ok()?;
        let raw = self.data.get(start..start.checked_add(bytes.len())?)?;
        let raw = raw.split(|&b| b == 0).next().unwrap_or(raw);
        Some(String::from_utf8_lossy(raw).into_owned())
    }
}

/// Reads the `Geometry` record at `db_id`; `None` for another version or a damaged record.
#[must_use]
pub fn read(db: &Database32, payload: &[u8], fixes: &FixIndex, db_id: u64) -> Option<Geometry70> {
    if !db.is_7_0 {
        return None;
    }
    let img = Image {
        data: payload.get(db.data.clone())?,
        fixes,
    };
    let at = |o: u64| db_id.checked_add(o);
    let joints = img
        .items(at(192)?, 24)?
        .into_iter()
        .map(|j| {
            Some(Joint {
                id: img.int(j + 4)?,
                name: img.text(j + 8)?,
                scale: img.float(j + 20)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let elements = img
        .items(at(228)?, 120)?
        .into_iter()
        .map(|e| {
            let lod = |l: u64| {
                Some(Lod {
                    index: (img.int(l + 4)?, img.int(l + 8)?),
                    vertex: (img.int(l + 12)?, img.int(l + 16)?),
                })
            };
            let dangling = img.int(e + 24)? != 0 && fixes.get(e + 20).is_none();
            let lods = if dangling {
                None
            } else {
                Some(
                    img.items(e + 20, 20)?
                        .into_iter()
                        .map(lod)
                        .collect::<Option<Vec<_>>>()?,
                )
            };
            Some(Element {
                name: img.text(e + 88)?,
                material_name: img.text(e + 76)?,
                diffuse: fixes.get(e + 44).map(|f| u64::from(f.value)),
                lods,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Geometry70 {
        aabb: img.aabb(at(32)?)?,
        geometry_box: img.aabb(at(132)?)?,
        joints,
        elements,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixes::PackFix;

    fn db(len: usize) -> Database32 {
        Database32 {
            structs: Vec::new(),
            files: Vec::new(),
            data: 0..len,
            is_7_0: true,
        }
    }

    #[test]
    fn reads_a_joint_and_rejects_damaged_vectors() {
        let mut d = vec![0u8; 440];
        d[196..200].copy_from_slice(&24u32.to_le_bytes()); // joints: 24 bytes
        d[404..408].copy_from_slice(&7i32.to_le_bytes()); // id of the joint at 400
        let fixes = FixIndex::new(&[PackFix {
            offset: 192,
            tag: 1,
            value: 400,
        }]);
        let g = read(&db(d.len()), &d, &fixes, 0).unwrap();
        assert_eq!((g.joints.len(), g.joints[0].id), (1, 7));
        assert!(g.elements.is_empty());
        // no pointer for a non-empty vector
        assert!(read(&db(d.len()), &d, &FixIndex::default(), 0).is_none());
        // size that is not a multiple of the entry size
        d[196] = 25;
        assert!(read(&db(d.len()), &d, &fixes, 0).is_none());
        // record outside the data image
        assert!(read(&db(d.len()), &d, &fixes, u64::MAX).is_none());
    }
}
