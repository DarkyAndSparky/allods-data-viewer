//! Object graph of a 32-bit resource database (`pack.bin` of the Bits32 layout).
//!
//! The data block is a memory image of C++ objects. Pointers are not stored in the image; the
//! pointer-fix table lists them (see `docs/formats/pack-fixes.md`). With the full table, and the
//! struct table that names every object type, the image can be walked as an object graph:
//!
//! | tag | meaning |
//! |---|---|
//! | 0 | pointer to an object; the value is the data-block offset of the target |
//! | 1 | pointer to an array of fields; the word after the pointer is the byte size |
//! | 2 | type tag of a named root object; the value is the index into the struct table |
//! | 3 | type tag of an embedded object or of an object that is only a target |
//! | 5 | pointer to a raw block (bone table, vertex declarations, a string); byte size follows |
//! | 6, 7 | the same as 2 and 3: some databases of a client store the two type tags four higher |
//!       | (`BaseLoceng.pak` of 1.2.3.0, `BaseLocrus.pak` of 1.1.7.7`; the counts of 6 and 7 equal |
//!       | the counts of 2 and 3 of the other language's database) |
//!
//! A value of [`NULL_BLOCK`] or a size of 0 is a null pointer. Strings are NUL terminated blocks
//! whose byte size includes the terminator (or exactly fill the block).
//!
//! Checked on the Cloud Pirates databases 1.1.4.11 to 1.2.3.0 (1 440 206 fix entries in 1.2.3.0;
//! every named root carries a type fix on its head). The tag meanings of the 7.0 and 1.1
//! databases differ (`pack-fixes.md`), so the graph reader is used for the Cloud Pirates family
//! only. Every accessor returns `None` for a field it cannot read; nothing panics on hostile input.

use std::collections::HashMap;

use crate::db32::Database32;
use crate::error::{Error, Result};
use crate::fixes::PackFix;
use crate::limits::Limits;
use crate::material::FixIndex;

/// Data-block offset that an empty pointer field refers to.
pub const NULL_BLOCK: u64 = 756;

/// Whether a fix tag names a type (2 and 3, or their 6 and 7 spelling).
#[must_use]
pub fn is_type_tag(tag: u8) -> bool {
    matches!(tag, 2 | 3 | 6 | 7)
}

/// Longest string read from a block.
const MAX_TEXT: u64 = 4096;
/// Most object heads collected.
const MAX_HEADS: usize = 4_000_000;

/// Read access to the object graph of one database. Borrows the inflated payload.
#[derive(Debug, Clone)]
pub struct Graph<'a> {
    payload: &'a [u8],
    fixes: FixIndex,
    names: HashMap<u64, String>,
    by_name: HashMap<String, u64>,
    structs: Vec<String>,
    /// Data block range inside `payload`.
    data: (u64, u64),
    /// Sorted data-block offsets of every typed object (tag 2 or 3 with a struct index).
    heads: Vec<u64>,
}

impl<'a> Graph<'a> {
    /// Builds the graph of `payload` (the inflated database) with its fix table.
    ///
    /// # Errors
    ///
    /// Returns an error when the fix table is larger than the limit.
    pub fn new(
        db: &Database32,
        payload: &'a [u8],
        fixes: &[PackFix],
        limits: &Limits,
    ) -> Result<Self> {
        if fixes.len() as u64 > limits.max_fixes {
            return Err(Error::limit("pack fix count exceeds the limit"));
        }
        let mut names = HashMap::new();
        let mut by_name = HashMap::new();
        for f in &db.files {
            by_name.insert(f.name.to_ascii_lowercase(), f.db_id);
            names.insert(f.db_id, f.name.clone());
        }
        let mut heads: Vec<u64> = fixes
            .iter()
            .filter(|f| is_type_tag(f.tag) && (f.value as usize) < db.structs.len())
            .map(|f| f.offset)
            .collect();
        heads.sort_unstable();
        heads.dedup();
        heads.truncate(MAX_HEADS);
        Ok(Self {
            payload,
            fixes: FixIndex::new(fixes),
            names,
            by_name,
            structs: db.structs.clone(),
            data: (db.data.start as u64, db.data.end as u64),
            heads,
        })
    }

    /// The fix at data-block offset `offset`.
    #[must_use]
    pub fn fix(&self, offset: u64) -> Option<PackFix> {
        self.fixes.get(offset)
    }

    /// Database id (data-block offset) of the named resource; names compare case-insensitively.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<u64> {
        self.by_name.get(&name.to_ascii_lowercase()).copied()
    }

    /// Every named resource whose lower-case name contains `part`.
    #[must_use]
    pub fn find_containing(&self, part: &str) -> Vec<(u64, &'_ str)> {
        let needle = part.to_ascii_lowercase();
        let mut out: Vec<(u64, &str)> = self
            .names
            .iter()
            .filter(|(_, n)| n.to_ascii_lowercase().contains(&needle))
            .map(|(id, n)| (*id, n.as_str()))
            .collect();
        out.sort_by(|a, b| a.1.cmp(b.1));
        out
    }

    /// Resource name of the object at `id`, when it is a named root.
    #[must_use]
    pub fn name(&self, id: u64) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    /// Struct name of the object at `id` (without the `struct NDb::` prefix), from the type tag
    /// on its head.
    #[must_use]
    pub fn struct_name(&self, id: u64) -> Option<&str> {
        let f = self.fixes.get(id)?;
        if !is_type_tag(f.tag) {
            return None;
        }
        self.structs.get(f.value as usize).map(String::as_str)
    }

    /// One past the last byte of the object at `id`: the next object head, or the end of the
    /// data block.
    #[must_use]
    pub fn extent(&self, id: u64) -> u64 {
        self.heads
            .binary_search(&id)
            .ok()
            .and_then(|i| self.heads.get(i + 1))
            .copied()
            .unwrap_or(self.data.1)
            .max(id)
    }

    /// Target of the object pointer at `offset` (tag 0).
    #[must_use]
    pub fn obj(&self, offset: u64) -> Option<u64> {
        let f = self.fixes.get(offset)?;
        (f.tag == 0).then(|| u64::from(f.value))
    }

    /// Resource name of the object a pointer at `offset` refers to.
    #[must_use]
    pub fn obj_name(&self, offset: u64) -> Option<&str> {
        self.names.get(&self.obj(offset)?).map(String::as_str)
    }

    /// Struct name of the object a pointer at `offset` refers to.
    #[must_use]
    pub fn obj_struct(&self, offset: u64) -> Option<&str> {
        self.struct_name(self.obj(offset)?)
    }

    /// The array (or raw block) a tag 1 or 5 field at `offset` points to: the target offset
    /// and its byte size. `None` for a null pointer or a field of another tag.
    #[must_use]
    pub fn array(&self, offset: u64) -> Option<(u64, u64)> {
        let f = self.fixes.get(offset)?;
        if !matches!(f.tag, 1 | 5) {
            return None;
        }
        let target = u64::from(f.value);
        if target == NULL_BLOCK {
            return None;
        }
        let size = u64::from(self.word(offset.checked_add(4)?)?);
        (size != 0).then_some((target, size))
    }

    /// The string a tag 1 or 5 field at `offset` points to.
    #[must_use]
    pub fn text(&self, offset: u64) -> Option<String> {
        let (target, size) = self.array(offset)?;
        if size > MAX_TEXT {
            return None;
        }
        let raw = self.bytes(target, size)?;
        let raw = raw.split(|&c| c == 0).next().unwrap_or_default();
        if raw.is_empty() || !raw.is_ascii() {
            return None;
        }
        Some(String::from_utf8_lossy(raw).into_owned())
    }

    /// Little-endian word of the data block at `offset`.
    #[must_use]
    pub fn word(&self, offset: u64) -> Option<u32> {
        let b = self.bytes(offset, 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Little-endian float of the data block at `offset`.
    #[must_use]
    pub fn float(&self, offset: u64) -> Option<f32> {
        self.word(offset).map(f32::from_bits)
    }

    /// Every object pointer (tag 0) at 4-byte steps inside `offset..offset+len`.
    #[must_use]
    pub fn objects_in(&self, offset: u64, len: u64) -> Vec<u64> {
        let mut out = Vec::new();
        let end = offset.saturating_add(len);
        let mut at = offset;
        while at < end {
            if let Some(t) = self.obj(at) {
                out.push(t);
            }
            at = at.saturating_add(4);
        }
        out
    }

    /// The data block of the payload (what offsets of this graph refer to).
    #[must_use]
    pub fn data_block(&self) -> &'a [u8] {
        self.payload
            .get(self.data.0 as usize..self.data.1 as usize)
            .unwrap_or_default()
    }

    /// Data-block offset of the first byte of [`Graph::data_block`].
    #[must_use]
    pub fn data_offset(&self) -> u64 {
        self.data.0
    }

    /// The pointer-fix index of the graph.
    #[must_use]
    pub fn fixes(&self) -> &FixIndex {
        &self.fixes
    }

    /// Bytes of the data block.
    #[must_use]
    pub fn bytes(&self, offset: u64, len: u64) -> Option<&'a [u8]> {
        let start = self.data.0.checked_add(offset)?;
        let end = start.checked_add(len)?;
        if end > self.data.1 {
            return None;
        }
        let s = usize::try_from(start).ok()?;
        let e = usize::try_from(end).ok()?;
        self.payload.get(s..e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::DbFile;

    fn fix(offset: u64, tag: u8, value: u32) -> PackFix {
        PackFix { offset, tag, value }
    }

    /// Image: object A at 0 (struct 1) with an array field at +8 (8 bytes at 100, size word at
    /// +12), an object pointer at +16 (B at 300, struct 0), a string at +20 (at 200, size 6)
    /// and a null string at +28.
    fn synthetic() -> (Database32, Vec<u8>, Vec<PackFix>) {
        let mut d = vec![0u8; 1024];
        d[100..108].copy_from_slice(&[0, 0, 0, 0, 0, 0, 0x80, 0x3F]);
        d[200..206].copy_from_slice(b"Board\0");
        d[304..308].copy_from_slice(&7u32.to_le_bytes());
        d[12..16].copy_from_slice(&8u32.to_le_bytes());
        d[24..28].copy_from_slice(&6u32.to_le_bytes());
        d[32..36].copy_from_slice(&0u32.to_le_bytes());
        let fixes = vec![
            fix(0, 2, 1),
            fix(8, 1, 100),
            fix(16, 0, 300),
            fix(20, 5, 200),
            fix(28, 5, NULL_BLOCK as u32),
            fix(300, 3, 0),
        ];
        let db = Database32 {
            structs: vec!["B".into(), "A".into()],
            files: vec![DbFile {
                name: "X.(VesselItem).xdb".into(),
                db_id: 0,
            }],
            data: 0..1024,
            is_7_0: false,
        };
        (db, d, fixes)
    }

    #[test]
    fn reads_pointers_arrays_strings_and_types() {
        let (db, d, fixes) = synthetic();
        let g = Graph::new(&db, &d, &fixes, &Limits::default()).unwrap();
        assert_eq!(g.struct_name(0), Some("A"));
        assert_eq!(g.obj_struct(16), Some("B"));
        assert_eq!(g.obj(16), Some(300));
        assert_eq!(g.array(8), Some((100, 8)));
        assert_eq!(g.text(20), Some("Board".into()));
        assert_eq!(g.array(28), None);
        assert_eq!(g.word(304), Some(7));
        assert_eq!(g.float(104), Some(1.0));
        assert_eq!(g.extent(0), 300);
        assert_eq!(g.extent(300), 1024);
        assert_eq!(g.objects_in(0, 36), vec![300]);
        assert_eq!(g.bytes(100, 8), Some(&[0, 0, 0, 0, 0, 0, 0x80, 0x3F][..]));
    }

    #[test]
    fn type_tags_spelled_six_and_seven_read_the_same() {
        let (db, d, fixes) = synthetic();
        let alt: Vec<PackFix> = fixes
            .into_iter()
            .map(|f| PackFix {
                tag: match f.tag {
                    2 => 6,
                    3 => 7,
                    t => t,
                },
                ..f
            })
            .collect();
        let g = Graph::new(&db, &d, &alt, &Limits::default()).unwrap();
        assert_eq!(g.struct_name(0), Some("A"));
        assert_eq!(g.obj_struct(16), Some("B"));
        assert_eq!(g.extent(0), 300);
        assert!(g.objects_in(0, 36).contains(&300));
    }

    #[test]
    fn names_are_found_case_insensitively_and_unreadable_fields_are_none() {
        let (db, d, fixes) = synthetic();
        let g = Graph::new(&db, &d, &fixes, &Limits::default()).unwrap();
        assert_eq!(g.find("x.(vesselitem).xdb"), Some(0));
        assert_eq!(g.find("nope"), None);
        assert_eq!(g.find_containing("vesselitem").len(), 1);
        assert_eq!(g.name(0), Some("X.(VesselItem).xdb"));
        assert_eq!(g.name(1), None);
        assert_eq!(g.obj(1000), None);
        assert_eq!(g.array(16), None);
        assert_eq!(g.text(8), None);
        assert_eq!(g.word(u64::MAX), None);
        assert_eq!(g.bytes(1020, 8), None);
    }

    #[test]
    fn truncated_images_never_panic() {
        let (db, d, fixes) = synthetic();
        for cut in 0..d.len() {
            let g = Graph::new(&db, &d[..cut], &fixes, &Limits::default()).unwrap();
            let _ = g.text(20);
            let _ = g.array(8);
            let _ = g.word(304);
        }
        // A fix table over the limit is refused.
        let many = vec![fix(0, 0, 0); 10];
        let small = Limits {
            max_fixes: 5,
            ..Limits::default()
        };
        assert!(Graph::new(&db, &d, &many, &small).is_err());
    }
}
