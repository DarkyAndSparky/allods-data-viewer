//! `VisualItem` and `TexturePatch` records of the 7.0 database: what a worn thing hides and paints.
//!
//! Offsets are those of `V7_0_00_76` in the p0pmann fork of EditorTools (MIT; no code copied).
//! Compared with the server `.xdb` of an older version (4.0.4.42): see `docs/formats/bin-db.md`.

use crate::db32::Database32;
use crate::geom70::Image;
use crate::material::FixIndex;

/// Name of a dress slot number, as paired with the server `.xdb` of 4.0.4.42; `None` for a
/// number not seen there.
#[must_use]
pub fn slot_name(slot: i32) -> Option<&'static str> {
    Some(match slot {
        0 => "HELM",
        1 => "ARMOR",
        2 => "PANTS",
        3 => "BOOTS",
        4 => "MANTLE",
        5 => "GLOVES",
        6 => "BRACERS",
        7 => "BELT",
        12 => "CLOAK",
        13 => "SHIRT",
        14 => "MAINHAND",
        15 => "OFFHAND",
        16 => "RANGED",
        18 => "TABARD",
        22 => "LIFESTYLEHEAD",
        23 => "LIFESTYLEBACK",
        24 => "LIFESTYLESUIT",
        25 => "LIFESTYLEUNDERWEAR",
        34 => "LIFESTYLESHOULDER",
        38 => "UNDRESSABLE",
        39 => "TWOHANDED",
        40 => "DUALWIELD",
        _ => return None,
    })
}

/// Female, male and unisex lists, in that order.
pub type PerSex<T> = [Vec<T>; 3];

/// The fields of a `VisualItem` that choose the look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualItem {
    /// Number of the dress slot.
    pub dress_slot: i32,
    /// Model elements hidden while the item is worn.
    pub hidden_geosets: PerSex<String>,
    /// Database id of the `TexturePatch` resource.
    pub texture_patches: Option<u64>,
}

/// A texture laid over a rectangle of the body texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// `x1`, `x2`, `y1`, `y2` as stored.
    pub rectangle: [f32; 4],
    /// Database id of the texture.
    pub texture: Option<u64>,
}

fn image<'a>(db: &Database32, payload: &'a [u8], fixes: &'a FixIndex) -> Option<Image<'a>> {
    let data = payload.get(db.data.clone())?;
    db.is_7_0.then_some(Image { data, fixes })
}

/// Reads the `VisualItem` at `db_id`; `None` for another version or a damaged record.
#[must_use]
pub fn visual_item(
    db: &Database32,
    payload: &[u8],
    fixes: &FixIndex,
    db_id: u64,
) -> Option<VisualItem> {
    let img = image(db, payload, fixes)?;
    let at = |o: u64| db_id.checked_add(o);
    let list = |o: u64| {
        img.items(at(o)?, 12)?
            .into_iter()
            .map(|e| img.text(e))
            .collect::<Option<Vec<_>>>()
    };
    Some(VisualItem {
        dress_slot: img.int(at(116)?)?,
        hidden_geosets: [list(172)?, list(188)?, list(204)?],
        texture_patches: fixes.get(at(324)?).map(|f| u64::from(f.value)),
    })
}

/// Reads the `TexturePatch` at `db_id`.
#[must_use]
pub fn texture_patch(
    db: &Database32,
    payload: &[u8],
    fixes: &FixIndex,
    db_id: u64,
) -> Option<PerSex<Patch>> {
    let img = image(db, payload, fixes)?;
    let list = |o: u64| {
        img.items(db_id.checked_add(o)?, 32)?
            .into_iter()
            .map(|e| {
                Some(Patch {
                    rectangle: [
                        img.float(e + 8)?,
                        img.float(e + 12)?,
                        img.float(e + 16)?,
                        img.float(e + 20)?,
                    ],
                    texture: fixes.get(e + 24).map(|f| u64::from(f.value)),
                })
            })
            .collect::<Option<Vec<_>>>()
    };
    Some([list(24)?, list(40)?, list(56)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixes::PackFix;

    #[test]
    fn reads_slot_and_hidden_part_and_rejects_other_versions() {
        let mut d = vec![0u8; 420];
        d[116..120].copy_from_slice(&5i32.to_le_bytes());
        d[192..196].copy_from_slice(&12u32.to_le_bytes()); // male list: one string
        d[404..408].copy_from_slice(&7u32.to_le_bytes()); // its length
        d[412..418].copy_from_slice(b"hair_1");
        let fix = |offset, value| PackFix {
            offset,
            tag: 1,
            value,
        };
        let fixes = FixIndex::new(&[fix(188, 400), fix(400, 412)]);
        let mut db = Database32 {
            structs: Vec::new(),
            files: Vec::new(),
            data: 0..d.len(),
            is_7_0: true,
        };
        let item = visual_item(&db, &d, &fixes, 0).expect("item");
        assert_eq!(item.dress_slot, 5);
        assert_eq!(item.hidden_geosets[1], ["hair_1"]);
        assert!(item.texture_patches.is_none());
        db.is_7_0 = false;
        assert!(visual_item(&db, &d, &fixes, 0).is_none());
    }
}
