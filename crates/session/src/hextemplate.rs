//! Data templates for the Hex workspace: a JSON description of named fields is laid over bytes
//! and the result is a flat list of fields with offset, size, type and value.
//!
//! ```json
//! { "name": "Header", "endian": "little", "fields": [
//!   { "name": "magic", "type": "string", "len": 4 },
//!   { "name": "count", "type": "u32" },
//!   { "name": "items", "type": "array", "count": "count",
//!     "fields": [ { "name": "id", "type": "u16" }, { "name": "size", "type": "u16" } ] } ] }
//! ```
//!
//! `count` may also be `"rest"`: the record repeats until the data ends. A field with `"peek": true`
//! is read but does not move the position (a table that overlaps the bytes that follow it).
//!
//! Types: `u8 u16 u32 u64 i8 i16 i32 i64 f32 f64`, `bytes` and `string` (with `len`), `array`
//! (with `count` and either `fields` for a record or `of` for one scalar type) and `struct`
//! (with `fields`). `len`, `count` and `offset` are a number or the name of an earlier integer
//! field. Nothing is executed; the work is bounded by [`MAX_FIELDS`] and [`MAX_DEPTH`].

use serde_json::Value;
use std::collections::HashMap;

/// Templates for formats described in `docs/formats`: `(name, JSON text)`.
pub const BUILTIN: &[(&str, &str)] = &[
    ("example", include_str!("../templates/example.json")),
    ("blobs", include_str!("../templates/blobs.json")),
    ("geometry", include_str!("../templates/geometry.json")),
    ("texture", include_str!("../templates/texture.json")),
    (
        "game-version",
        include_str!("../templates/game-version.json"),
    ),
];

/// The text of a built-in template.
#[must_use]
pub fn builtin(name: &str) -> Option<&'static str> {
    BUILTIN.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

/// The most fields one run lists.
pub const MAX_FIELDS: usize = 4000;
/// The deepest nesting of records and arrays.
pub const MAX_DEPTH: usize = 8;
const MAX_TEXT: usize = 64;
const MAX_SHOWN_BYTES: usize = 16;

/// One field found in the data.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Dotted name, with array indexes: `items[2].id`.
    pub path: String,
    /// Offset of the first byte.
    pub offset: u64,
    /// Size in bytes (0 for a record or an array header).
    pub len: u64,
    /// The type as written in the template.
    pub type_name: String,
    /// The value as text (empty for a record).
    pub value: String,
}

/// The outcome of laying a template over data.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    /// The template's own name.
    pub name: String,
    /// The fields found, in file order of the template.
    pub fields: Vec<Field>,
    /// True when the field limit was reached.
    pub truncated: bool,
    /// True when the data is the inflated content of a zlib stream, so the offsets are not those
    /// of the stored bytes.
    pub inflated: bool,
    /// Why the run stopped early (data ended, a bad reference); the fields before it are valid.
    pub error: Option<String>,
}

struct Run<'a> {
    data: &'a [u8],
    big: bool,
    out: Layout,
    values: HashMap<String, u64>,
}

type Step = Result<(), String>;

/// Parses the template text and lays it over `data`.
///
/// # Errors
/// Returns a message when the text is not a valid template; a template that runs off the end of
/// the data is not an error: it is reported in [`Layout::error`] together with the fields so far.
pub fn apply(template: &str, data: &[u8]) -> Result<Layout, String> {
    let root: Value =
        serde_json::from_str(template).map_err(|e| format!("template is not valid JSON: {e}"))?;
    let big = match root.get("endian").and_then(Value::as_str) {
        None | Some("little") => false,
        Some("big") => true,
        Some(other) => {
            return Err(format!(
                "endian must be \"little\" or \"big\", not \"{other}\""
            ));
        }
    };
    let fields = root
        .get("fields")
        .and_then(Value::as_array)
        .ok_or("the template needs a \"fields\" list")?;
    let name = root
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mut run = Run {
        data,
        big,
        out: Layout {
            name,
            ..Layout::default()
        },
        values: HashMap::new(),
    };
    let mut pos = 0u64;
    let result = record(&mut run, fields, "", &mut pos, 0);
    if let Err(e) = result {
        if e == STOP {
            run.out.truncated = true;
        } else if e.starts_with("template:") {
            return Err(e);
        } else {
            run.out.error = Some(e);
        }
    }
    Ok(run.out)
}

const STOP: &str = "field limit";

fn record(run: &mut Run, fields: &[Value], prefix: &str, pos: &mut u64, depth: usize) -> Step {
    if depth > MAX_DEPTH {
        return Err("template: nesting is deeper than the limit".to_owned());
    }
    for f in fields {
        field(run, f, prefix, pos, depth)?;
    }
    Ok(())
}

fn number_or_ref(run: &Run, v: Option<&Value>, what: &str) -> Result<Option<u64>, String> {
    match v {
        None => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("template: {what} must be a whole number")),
        Some(Value::String(name)) => run.values.get(name).copied().map(Some).ok_or_else(|| {
            format!("template: {what} refers to `{name}`, which is not an earlier integer field")
        }),
        Some(_) => Err(format!("template: {what} must be a number or a field name")),
    }
}

fn add(run: &mut Run, f: Field) -> Step {
    if run.out.fields.len() >= MAX_FIELDS {
        return Err(STOP.to_owned());
    }
    run.out.fields.push(f);
    Ok(())
}

fn field(run: &mut Run, spec: &Value, prefix: &str, pos: &mut u64, depth: usize) -> Step {
    let start = *pos;
    let result = field_at(run, spec, prefix, pos, depth);
    if spec.get("peek").and_then(Value::as_bool) == Some(true) && result.is_ok() {
        *pos = start;
    }
    result
}

fn field_at(run: &mut Run, spec: &Value, prefix: &str, pos: &mut u64, depth: usize) -> Step {
    let name = spec.get("name").and_then(Value::as_str).unwrap_or("");
    let kind = spec
        .get("type")
        .and_then(Value::as_str)
        .ok_or("template: every field needs a \"type\"")?;
    let path = match (prefix.is_empty(), name.is_empty()) {
        (_, true) => prefix.to_owned(),
        (true, false) => name.to_owned(),
        (false, false) => format!("{prefix}.{name}"),
    };
    if let Some(at) = number_or_ref(run, spec.get("offset"), "offset")? {
        *pos = at;
    }
    match kind {
        "struct" => {
            let inner = spec
                .get("fields")
                .and_then(Value::as_array)
                .ok_or("template: a struct needs \"fields\"")?;
            add(
                run,
                Field {
                    path: path.clone(),
                    offset: *pos,
                    len: 0,
                    type_name: "struct".into(),
                    value: String::new(),
                },
            )?;
            record(run, inner, &path, pos, depth + 1)
        }
        "array" => {
            let to_end = spec.get("count").and_then(Value::as_str) == Some("rest");
            let count = if to_end {
                u64::MAX
            } else {
                number_or_ref(run, spec.get("count"), "count")?
                    .ok_or("template: an array needs \"count\"")?
            };
            let label = if to_end {
                "until the end".to_owned()
            } else {
                format!("{count} items")
            };
            add(
                run,
                Field {
                    path: path.clone(),
                    offset: *pos,
                    len: 0,
                    type_name: "array".into(),
                    value: label,
                },
            )?;
            for i in 0..count {
                if to_end && *pos >= run.data.len() as u64 {
                    break;
                }
                let item = format!("{path}[{i}]");
                if let Some(inner) = spec.get("fields").and_then(Value::as_array) {
                    add(
                        run,
                        Field {
                            path: item.clone(),
                            offset: *pos,
                            len: 0,
                            type_name: "struct".into(),
                            value: String::new(),
                        },
                    )?;
                    record(run, inner, &item, pos, depth + 1)?;
                } else if let Some(of) = spec.get("of") {
                    let mut scalar = of.clone();
                    if let Value::Object(m) = &mut scalar {
                        m.insert("name".into(), Value::String(String::new()));
                    }
                    field(run, &scalar, &item, pos, depth + 1)?;
                } else {
                    return Err("template: an array needs \"fields\" or \"of\"".to_owned());
                }
            }
            Ok(())
        }
        "bytes" | "string" => {
            let len = number_or_ref(run, spec.get("len"), "len")?
                .ok_or("template: bytes and string need \"len\"")?;
            let raw = take(run, *pos, len, &path)?;
            let value = if kind == "bytes" {
                let shown: Vec<String> = raw
                    .iter()
                    .take(MAX_SHOWN_BYTES)
                    .map(|b| format!("{b:02X}"))
                    .collect();
                format!(
                    "{}{}",
                    shown.join(" "),
                    if raw.len() > MAX_SHOWN_BYTES {
                        " ..."
                    } else {
                        ""
                    }
                )
            } else {
                let text: String = raw
                    .iter()
                    .take_while(|&&b| b != 0)
                    .take(MAX_TEXT)
                    .map(|&b| {
                        if (0x20..0x7F).contains(&b) {
                            char::from(b)
                        } else {
                            '.'
                        }
                    })
                    .collect();
                format!("\"{text}\"")
            };
            let f = Field {
                path,
                offset: *pos,
                len,
                type_name: kind.to_owned(),
                value,
            };
            *pos += len;
            add(run, f)
        }
        _ => {
            let size =
                scalar_size(kind).ok_or_else(|| format!("template: unknown type `{kind}`"))?;
            let raw = take(run, *pos, size, &path)?.to_vec();
            let (text, int) = scalar_value(kind, &raw, run.big);
            if let (Some(v), false) = (int, name.is_empty()) {
                run.values.insert(name.to_owned(), v);
            }
            let f = Field {
                path,
                offset: *pos,
                len: size,
                type_name: kind.to_owned(),
                value: text,
            };
            *pos += size;
            add(run, f)
        }
    }
}

fn take<'a>(run: &Run<'a>, pos: u64, len: u64, path: &str) -> Result<&'a [u8], String> {
    let end = pos.checked_add(len).filter(|&e| e <= run.data.len() as u64);
    match end {
        Some(e) => Ok(&run.data[pos as usize..e as usize]),
        None => Err(format!(
            "`{path}` needs {len} bytes at 0x{pos:X}, but the data ends at 0x{:X}",
            run.data.len()
        )),
    }
}

fn scalar_size(kind: &str) -> Option<u64> {
    Some(match kind {
        "u8" | "i8" => 1,
        "u16" | "i16" => 2,
        "u32" | "i32" | "f32" => 4,
        "u64" | "i64" | "f64" => 8,
        _ => return None,
    })
}

/// The text of a scalar and, for unsigned and non-negative integers, its value for references.
fn scalar_value(kind: &str, raw: &[u8], big: bool) -> (String, Option<u64>) {
    let mut buf = [0u8; 8];
    buf[..raw.len()].copy_from_slice(raw);
    if big {
        buf[..raw.len()].reverse();
    }
    let u = u64::from_le_bytes(buf);
    let bits = raw.len() * 8;
    let signed = |u: u64| -> i64 { ((u << (64 - bits)) as i64) >> (64 - bits) };
    match kind {
        "f32" => (f32::from_bits(u as u32).to_string(), None),
        "f64" => (f64::from_bits(u).to_string(), None),
        k if k.starts_with('i') => {
            let s = signed(u);
            (s.to_string(), u64::try_from(s).ok())
        }
        _ => (format!("{u} (0x{u:X})"), Some(u)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = r#"{ "name": "H", "fields": [
        { "name": "magic", "type": "string", "len": 4 },
        { "name": "count", "type": "u16" },
        { "name": "items", "type": "array", "count": "count",
          "fields": [ { "name": "id", "type": "u8" }, { "name": "w", "type": "i16" } ] } ] }"#;

    fn data() -> Vec<u8> {
        let mut d = b"ADV!".to_vec();
        d.extend(2u16.to_le_bytes());
        d.extend([7, 0xFE, 0xFF]);
        d.extend([9, 5, 0]);
        d
    }

    #[test]
    fn lays_named_fields_over_bytes_with_a_counted_array() {
        let l = apply(HEADER, &data()).expect("template");
        assert_eq!(l.error, None);
        let by = |p: &str| {
            l.fields
                .iter()
                .find(|f| f.path == p)
                .unwrap_or_else(|| panic!("{p}: {:?}", l.fields))
        };
        assert_eq!(by("magic").value, "\"ADV!\"");
        assert_eq!(by("count").offset, 4);
        assert_eq!(by("items[1].id").offset, 9);
        assert_eq!(by("items[0].w").value, "-2");
        assert_eq!(by("items[1].w").value, "5");
    }

    #[test]
    fn rest_repeats_to_the_end_and_peek_does_not_move() {
        let t = r#"{ "fields": [
            { "name": "look", "type": "u16", "peek": true },
            { "name": "all", "type": "array", "count": "rest", "fields": [ { "name": "n", "type": "u8" } ] } ] }"#;
        let l = apply(t, &[1, 2, 3]).expect("template");
        assert_eq!(l.error, None);
        assert_eq!(
            l.fields.iter().find(|f| f.path == "look").map(|f| f.offset),
            Some(0)
        );
        assert_eq!(l.fields.iter().filter(|f| f.type_name == "u8").count(), 3);
        assert_eq!(
            l.fields
                .iter()
                .find(|f| f.path == "all[0].n")
                .map(|f| f.offset),
            Some(0)
        );
    }

    #[test]
    fn built_in_templates_read_the_documented_layouts() {
        // blob list of a geometry file: vertices, indices, skeleton
        let mut g = Vec::new();
        for (id, body) in [
            (0u32, vec![0u8; 40]),
            (1, vec![0u8; 12]),
            (2, vec![0u8; 36]),
        ] {
            g.extend(id.to_le_bytes());
            g.extend((body.len() as u32).to_le_bytes());
            g.extend(body);
        }
        let l = apply(builtin("blobs").expect("blobs"), &g).expect("blobs");
        assert_eq!(l.error, None);
        assert_eq!(
            l.fields
                .iter()
                .filter(|f| f.path.ends_with(".data"))
                .count(),
            3
        );
        let l = apply(builtin("geometry").expect("geometry"), &g).expect("geometry");
        assert_eq!(l.error, None);
        let by = |p: &str| {
            l.fields
                .iter()
                .find(|f| f.path == p)
                .unwrap_or_else(|| panic!("{p}"))
        };
        assert_eq!((by("vertices").offset, by("vertices").len), (8, 40));
        assert_eq!(by("skeleton_tables[3].count").offset, 104);
        assert_eq!(by("skeleton").offset, 76);
        assert_eq!(by("skeleton").len, 36);
        // texture chunks, smallest level first
        let mut t = Vec::new();
        for (mip, n) in [(1i32, 4u32), (0, 16)] {
            t.extend(mip.to_le_bytes());
            t.extend(n.to_le_bytes());
            t.extend(vec![0u8; n as usize]);
        }
        let l = apply(builtin("texture").expect("texture"), &t).expect("texture");
        assert_eq!(l.error, None);
        assert_eq!(
            l.fields
                .iter()
                .filter(|f| f.path.ends_with(".pixels"))
                .count(),
            2
        );
        // the others at least parse
        for (name, text) in BUILTIN {
            assert!(apply(text, &[0u8; 64]).is_ok(), "{name}");
        }
    }

    #[test]
    fn big_endian_and_absolute_offsets() {
        let t = r#"{ "endian": "big", "fields": [ { "name": "a", "type": "u16", "offset": 1 } ] }"#;
        let l = apply(t, &[0, 1, 2, 3]).expect("template");
        assert_eq!(l.fields[0].value, "258 (0x102)");
    }

    #[test]
    fn running_off_the_end_keeps_the_fields_before_it() {
        let l = apply(HEADER, &data()[..8]).expect("template");
        assert!(
            l.error.as_deref().is_some_and(|e| e.contains("needs")),
            "{:?}",
            l.error
        );
        assert!(l.fields.iter().any(|f| f.path == "count"));
    }

    #[test]
    fn bad_templates_are_refused_with_a_reason() {
        assert!(apply("nope", &[]).is_err());
        assert!(
            apply(
                r#"{ "fields": [ { "name": "x", "type": "u99" } ] }"#,
                &[0; 8]
            )
            .is_err()
        );
        let e = apply(
            r#"{ "fields": [ { "name": "x", "type": "bytes", "len": "missing" } ] }"#,
            &[0; 8],
        )
        .unwrap_err();
        assert!(e.contains("missing"), "{e}");
        assert!(apply(r#"{ "endian": "middle", "fields": [] }"#, &[]).is_err());
    }

    #[test]
    fn a_huge_count_is_cut_at_the_field_limit() {
        let t = r#"{ "fields": [ { "name": "a", "type": "array", "count": 1000000, "of": { "type": "u8" } } ] }"#;
        let l = apply(t, &vec![0u8; 1_000_000]).expect("template");
        assert!(l.truncated);
        assert_eq!(l.fields.len(), MAX_FIELDS);
    }
}
