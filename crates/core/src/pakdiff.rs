//! Compares the directories of two archives (for example the same `.pak` of two client versions).
//!
//! Only the catalogue is read: path, size and the CRC32 the archive stores. Nothing is inflated.

use crate::pak::Entry;
use std::collections::BTreeMap;

/// What differs between two lists of archive entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryDiff {
    /// Paths only in the second list.
    pub added: Vec<String>,
    /// Paths only in the first list.
    pub removed: Vec<String>,
    /// Paths in both whose size or stored checksum differs.
    pub changed: Vec<String>,
}

impl EntryDiff {
    /// True when the two lists describe the same files.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }

    /// The number of differing paths.
    #[must_use]
    pub fn total(&self) -> usize {
        self.added.len() + self.removed.len() + self.changed.len()
    }
}

/// Compares two entry lists by path. An entry counts as changed when its size differs, or when
/// both archives store a checksum and the checksums differ (archives of other kinds store none,
/// shown as `0`, and are compared by size only). Lists come out sorted by path.
#[must_use]
pub fn diff_entries(a: &[Entry], b: &[Entry]) -> EntryDiff {
    fn index(list: &[Entry]) -> BTreeMap<&str, (u64, u32)> {
        list.iter()
            .map(|e| (e.path.as_str(), (e.size, e.crc32)))
            .collect()
    }
    let (ia, ib) = (index(a), index(b));
    let mut out = EntryDiff::default();
    for (path, (size, crc)) in &ia {
        match ib.get(path) {
            None => out.removed.push((*path).to_owned()),
            Some((s2, c2)) => {
                let both_sums = *crc != 0 && *c2 != 0;
                if size != s2 || (both_sums && crc != c2) {
                    out.changed.push((*path).to_owned());
                }
            }
        }
    }
    for path in ib.keys() {
        if !ia.contains_key(path) {
            out.added.push((*path).to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::Limits;
    use crate::pak::{PakArchive, testutil::make_zip};
    use std::io::Cursor;

    fn entries(files: &[(&str, &[u8])]) -> Vec<Entry> {
        let list: Vec<(&str, &[u8], bool)> = files.iter().map(|(n, d)| (*n, *d, false)).collect();
        let pak = PakArchive::open(Cursor::new(make_zip(&list)), Limits::default()).expect("open");
        pak.entries().to_vec()
    }

    #[test]
    fn lists_added_removed_and_changed_sorted() {
        let a = entries(&[
            ("keep.txt", b"1"),
            ("gone.txt", b"2"),
            ("size.txt", b"abc"),
            ("sum.txt", b"aaaa"),
        ]);
        let b = entries(&[
            ("keep.txt", b"1"),
            ("new.txt", b"5"),
            ("size.txt", b"abcdef"),
            ("sum.txt", b"bbbb"),
        ]);
        let d = diff_entries(&a, &b);
        assert_eq!(d.added, vec!["new.txt"]);
        assert_eq!(d.removed, vec!["gone.txt"]);
        assert_eq!(d.changed, vec!["size.txt", "sum.txt"]);
        assert_eq!(d.total(), 4);
        assert!(!d.is_empty());
    }

    #[test]
    fn equal_lists_and_empty_lists() {
        let a = entries(&[("a", b"x"), ("b", b"y")]);
        assert!(diff_entries(&a, &a).is_empty());
        assert!(diff_entries(&[], &[]).is_empty());
        let d = diff_entries(&[], &a);
        assert_eq!(d.added, vec!["a", "b"]);
        assert!(d.removed.is_empty());
    }

    #[test]
    fn entries_without_a_stored_checksum_are_compared_by_size() {
        let a = entries(&[("f", b"aaaa")]);
        let mut b = entries(&[("f", b"bbbb")]);
        // Same size, different content, but one side stores no checksum: not reported.
        b[0].crc32 = 0;
        assert!(diff_entries(&a, &b).is_empty());
        // The sizes differ: reported.
        let c = entries(&[("f", b"bb")]);
        assert_eq!(diff_entries(&a, &c).changed, vec!["f"]);
    }
}
