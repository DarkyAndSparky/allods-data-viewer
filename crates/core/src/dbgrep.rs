//! Search by content in a resource database: text stored in the data image (names, paths,
//! identifiers), each hit tied to the resource (record) it lies in. The record layouts of the
//! database are not decoded here, so this finds text, not numbers.

use crate::db::{Database, DbFile};

/// Longest string taken into account.
const MAX_STRING: usize = 512;

/// One text found in the data image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Offset in the data image (the database id of a record is an offset in the same image).
    pub offset: u64,
    /// The text.
    pub text: String,
    /// The resource the text lies in: the one with the greatest id not above the offset.
    pub resource: Option<DbFile>,
    /// The struct type of that resource, when known.
    pub kind: Option<String>,
}

fn printable(b: u8) -> bool {
    (0x20..0x7f).contains(&b) || b == b'\t'
}

/// Finds texts of at least `min_len` characters that contain `needle` (any case), at most
/// `limit` of them. `payload` is the inflated database, `db` its parsed form.
#[must_use]
pub fn grep(
    payload: &[u8],
    db: &Database,
    needle: &str,
    min_len: usize,
    limit: usize,
) -> Vec<Match> {
    let image = payload.get(db.data.clone()).unwrap_or(&[]);
    let needle = needle.to_lowercase();
    let min_len = min_len.max(needle.chars().count()).max(1);
    let tags = db.type_tags(payload);
    let mut out = Vec::new();
    let mut i = 0;
    while i < image.len() && out.len() < limit {
        if !printable(image[i]) {
            i += 1;
            continue;
        }
        let s = i;
        while i < image.len() && printable(image[i]) && i - s < MAX_STRING {
            i += 1;
        }
        if i - s < min_len {
            continue;
        }
        let text = String::from_utf8_lossy(&image[s..i]).into_owned();
        if !text.to_lowercase().contains(&needle) {
            continue;
        }
        let at = s as u64;
        let k = db.files.partition_point(|f| f.db_id <= at);
        let resource = k.checked_sub(1).and_then(|k| db.files.get(k)).cloned();
        let kind = resource
            .as_ref()
            .and_then(|f| tags.get(&f.db_id).map(|t| (*t).to_owned()));
        out.push(Match {
            offset: at,
            text,
            resource,
            kind,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(files: Vec<(u64, &str)>, len: usize) -> Database {
        Database {
            version: [0; 12],
            structs: vec![],
            files: files
                .into_iter()
                .map(|(db_id, n)| DbFile {
                    name: n.into(),
                    db_id,
                })
                .collect(),
            data: 0..len,
            fix_count: 0,
            fixes_at: 0,
            pointer_size: 8,
            fix_entry_size: 16,
            packs: vec![],
        }
    }

    #[test]
    fn hits_belong_to_the_record_they_lie_in() {
        let mut p = vec![0u8; 8];
        p.extend_from_slice(b"Textures/Wolf.dds");
        p.extend_from_slice(&[0, 0, 0]);
        p.extend_from_slice(b"other wolf text");
        let d = db(vec![(0, "first"), (24, "second")], p.len());
        let m = grep(&p, &d, "WOLF", 4, 10);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].offset, 8);
        assert_eq!(m[0].resource.as_ref().unwrap().name, "first");
        assert_eq!(m[1].resource.as_ref().unwrap().name, "second");
        assert_eq!(grep(&p, &d, "wolf", 4, 1).len(), 1);
        assert!(grep(&p, &d, "nothing", 4, 10).is_empty());
    }

    #[test]
    fn a_text_before_the_first_record_has_no_resource() {
        let p = b"hello world".to_vec();
        let d = db(vec![(5, "r")], p.len());
        let m = grep(&p, &d, "hello", 3, 5);
        assert!(m[0].resource.is_none());
    }
}
