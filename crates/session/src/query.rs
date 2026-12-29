//! Finding files by their properties: kind, name, size and, for textures, width and height.
//! Used by `adv query`; it walks the folder and the archives in it like the tree does.

use adv_core::browse::FileKind;

use crate::{Session, SessionError};

/// What a file must have to be listed; an empty field accepts everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// `model`, `texture`, `animation`, `audio`, `video`, `text`, `database` or `other`.
    pub kind: Option<FileKind>,
    /// Name pattern where `*` stands for any run of characters (case ignored).
    pub name: Option<String>,
    /// Smallest file size in bytes.
    pub min_size: Option<u64>,
    /// Largest file size in bytes.
    pub max_size: Option<u64>,
    /// Smallest texture width in pixels (the largest level); width and height limits select textures only.
    pub min_width: Option<u32>,
    /// Largest texture width.
    pub max_width: Option<u32>,
    /// Smallest texture height.
    pub min_height: Option<u32>,
    /// Largest texture height.
    pub max_height: Option<u32>,
    /// Fewest vertices of a model; vertex and triangle limits select models only.
    pub min_vertices: Option<u32>,
    /// Most vertices of a model.
    pub max_vertices: Option<u32>,
    /// Fewest triangles of a model.
    pub min_triangles: Option<u32>,
    /// Most triangles of a model.
    pub max_triangles: Option<u32>,
}

/// One file that passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Path inside the folder (archives count as folders).
    pub path: String,
    /// Kind judged by name.
    pub kind: FileKind,
    /// Size in bytes.
    pub size: u64,
    /// Pixel size, read only when a width or height limit is set.
    pub pixels: Option<(u32, u32)>,
    /// Vertex and triangle counts, read only when a model limit is set.
    pub mesh: Option<(u32, u32)>,
}

/// The name of a kind as `adv query --kind` spells it.
#[must_use]
pub fn kind_name(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Text => "text",
        FileKind::Texture => "texture",
        FileKind::Audio => "audio",
        FileKind::Video => "video",
        FileKind::Animation => "animation",
        FileKind::Model => "model",
        FileKind::Database => "database",
        FileKind::Other => "other",
    }
}

/// The kind named by `word`, if there is one.
#[must_use]
pub fn parse_kind(word: &str) -> Option<FileKind> {
    FileKind::ALL
        .into_iter()
        .find(|k| kind_name(*k).eq_ignore_ascii_case(word))
}

/// `*` wildcard match, ignoring ASCII case.
#[must_use]
pub fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let t: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut pi, mut ti, mut star) = (0, 0, None::<(usize, usize)>);
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

impl Query {
    fn needs_pixels(&self) -> bool {
        self.min_width.is_some()
            || self.max_width.is_some()
            || self.min_height.is_some()
            || self.max_height.is_some()
    }

    fn needs_mesh(&self) -> bool {
        self.min_vertices.is_some()
            || self.max_vertices.is_some()
            || self.min_triangles.is_some()
            || self.max_triangles.is_some()
    }

    fn mesh_ok(&self, (v, t): (u32, u32)) -> bool {
        self.min_vertices.is_none_or(|m| v >= m)
            && self.max_vertices.is_none_or(|m| v <= m)
            && self.min_triangles.is_none_or(|m| t >= m)
            && self.max_triangles.is_none_or(|m| t <= m)
    }

    fn pixels_ok(&self, (w, h): (u32, u32)) -> bool {
        self.min_width.is_none_or(|m| w >= m)
            && self.max_width.is_none_or(|m| w <= m)
            && self.min_height.is_none_or(|m| h >= m)
            && self.max_height.is_none_or(|m| h <= m)
    }
}

impl Session {
    /// Walks `start` (a folder or an archive, "" for the whole root) and returns up to `limit`
    /// files that fit `query`. A texture whose size cannot be read is left out when a width or
    /// height limit is set.
    ///
    /// # Errors
    ///
    /// Fails when `start` cannot be listed.
    pub fn query(
        &self,
        start: &str,
        query: &Query,
        limit: usize,
    ) -> Result<Vec<Hit>, SessionError> {
        let mut hits = Vec::new();
        let mut seen = 0usize;
        self.query_walk(start, query, limit, 0, &mut seen, &mut hits)?;
        Ok(hits)
    }

    /// Vertex and triangle counts of a geometry file; `None` when it cannot be read.
    fn mesh_counts(&self, vpath: &str) -> Option<(u32, u32)> {
        let raw = self.read(vpath).ok()?;
        let data = adv_core::geometry::inflate(&raw, &self.limits).ok()?;
        let g = adv_core::geometry::parse(&data, None).ok()?;
        let verts = g.vertex_data.len().checked_div(g.stride)?;
        Some((
            u32::try_from(verts).ok()?,
            u32::try_from(g.indices.len() / 3).ok()?,
        ))
    }

    fn query_walk(
        &self,
        vpath: &str,
        q: &Query,
        limit: usize,
        depth: usize,
        seen: &mut usize,
        hits: &mut Vec<Hit>,
    ) -> Result<(), SessionError> {
        if depth > 40 {
            return Ok(());
        }
        for item in self.list(vpath)? {
            if hits.len() >= limit || *seen >= crate::exportall::MAX_FOLDER_FILES {
                return Ok(());
            }
            let child = if vpath.is_empty() {
                item.name.clone()
            } else {
                format!("{vpath}/{}", item.name)
            };
            if item.is_dir {
                // A damaged archive must not stop the search of the rest.
                drop(self.query_walk(&child, q, limit, depth + 1, seen, hits));
                continue;
            }
            *seen += 1;
            let size = item.size.unwrap_or(0);
            let ok = q.kind.is_none_or(|k| k == item.kind)
                && q.name.as_deref().is_none_or(|p| glob(p, &item.name))
                && q.min_size.is_none_or(|m| size >= m)
                && q.max_size.is_none_or(|m| size <= m);
            if !ok {
                continue;
            }
            let mut pixels = None;
            if q.needs_pixels() {
                if item.kind != FileKind::Texture {
                    continue;
                }
                let got = self.preview(&child, adv_core::preview::Options::default());
                if let Ok(adv_core::preview::Preview::Image { width, height, .. }) = got {
                    pixels = Some((width, height));
                }
                match pixels {
                    Some(p) if q.pixels_ok(p) => {}
                    _ => continue,
                }
            }
            let mut mesh = None;
            if q.needs_mesh() {
                if item.kind != FileKind::Model {
                    continue;
                }
                mesh = self.mesh_counts(&child);
                match mesh {
                    Some(m) if q.mesh_ok(m) => {}
                    _ => continue,
                }
            }
            hits.push(Hit {
                path: child,
                kind: item.kind,
                size,
                pixels,
                mesh,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_and_kinds_are_read_case_insensitively() {
        assert!(glob("*.(texture).bin", "Hero.(Texture).BIN"));
        assert!(!glob("hero*", "a_hero.bin"));
        assert_eq!(parse_kind("MODEL"), Some(FileKind::Model));
        assert_eq!(parse_kind("sprite"), None);
        for k in FileKind::ALL {
            assert_eq!(parse_kind(kind_name(k)), Some(k));
        }
    }

    #[test]
    fn size_and_name_limits_pick_files_below_archives_too() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("a/b")).expect("mkdir");
        std::fs::write(dir.path().join("a/small.txt"), b"1").expect("write");
        std::fs::write(dir.path().join("a/b/big.txt"), vec![b'x'; 100]).expect("write");
        let s = Session::open(dir.path()).expect("open");
        let q = Query {
            min_size: Some(10),
            ..Query::default()
        };
        let hits = s.query("", &q, 10).expect("query");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "a/b/big.txt");
        let q = Query {
            name: Some("s*.txt".into()),
            kind: Some(FileKind::Text),
            ..Query::default()
        };
        assert_eq!(s.query("a", &q, 10).expect("query").len(), 1);
        assert_eq!(s.query("", &Query::default(), 1).expect("query").len(), 1);
        let q = Query {
            min_width: Some(1),
            ..Query::default()
        };
        assert!(s.query("", &q, 10).expect("query").is_empty());
    }
}
