//! What a model refers to: its parts and the textures each part uses, found by name in the
//! archives of the folder. Shown by `adv deps` and by the "Links" section of the info panel.

use crate::{Session, SessionError};

/// One reference from a part of a model to a texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dep {
    /// The part (element) of the model, such as `hair_3`.
    pub part: String,
    /// What the texture is for: `diffuse`, `bump`, `effect mask`, `env reflection`, `env specular`.
    pub role: &'static str,
    /// The resource name the database gives (`...(texture).xdb`, lower case).
    pub resource: String,
    /// The texture file in the folder, `None` when no archive has it.
    pub path: Option<String>,
}

impl Session {
    /// Every texture the parts of a model refer to, in database order.
    ///
    /// # Errors
    ///
    /// Fails when the file is not a model of the resource database.
    pub fn model_deps(&self, vpath: &str) -> Result<Vec<Dep>, SessionError> {
        let (elements, prefix) = self.bindings_of(vpath)?;
        let mut out = Vec::new();
        for e in &elements {
            let mut add = |role: &'static str, resource: Option<&String>| {
                let Some(resource) = resource else { return };
                let stem = resource.strip_suffix(".(texture).xdb").unwrap_or(resource);
                out.push(Dep {
                    part: e.name.clone(),
                    role,
                    resource: resource.clone(),
                    path: self.find_texture(&prefix, stem),
                });
            };
            add("diffuse", e.diffuse.as_ref());
            if let Some(p) = &e.params {
                add("bump", p.bump.as_ref());
                add("effect mask", p.effect_mask.as_ref());
                add("env reflection", p.env_reflection.as_ref());
                add("env specular", p.env_specular.as_ref());
            }
        }
        Ok(out)
    }
}

/// The references as indented text: a line per part, then its textures.
#[must_use]
pub fn deps_text(model: &str, deps: &[Dep]) -> String {
    let mut s = format!("{model}\n");
    let mut last = "";
    for d in deps {
        if d.part != last {
            s.push_str(&format!("  {}\n", d.part));
            last = &d.part;
        }
        let at = d.path.as_deref().unwrap_or("(not found in the archives)");
        s.push_str(&format!("    {}: {} -> {at}\n", d.role, d.resource));
    }
    if deps.is_empty() {
        s.push_str("  (no textures)\n");
    }
    s
}

/// The references as JSON: `{"model": ..., "textures": [{"part", "role", "resource", "path"}]}`.
#[must_use]
pub fn deps_json(model: &str, deps: &[Dep]) -> String {
    let items: Vec<serde_json::Value> = deps
        .iter()
        .map(|d| {
            serde_json::json!({
                "part": d.part, "role": d.role, "resource": d.resource, "path": d.path
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "model": model, "textures": items }))
        .unwrap_or_default()
}

fn dot_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The references as a Graphviz graph: model -> part -> texture (a missing file is drawn dashed).
#[must_use]
pub fn deps_dot(model: &str, deps: &[Dep]) -> String {
    let mut s = String::from("digraph deps {\n  rankdir=LR;\n");
    let m = dot_quote(model);
    s.push_str(&format!("  {m} [shape=box];\n"));
    let mut parts: Vec<&str> = Vec::new();
    for d in deps {
        if !parts.contains(&d.part.as_str()) {
            parts.push(&d.part);
            s.push_str(&format!(
                "  {m} -> {};\n",
                dot_quote(&format!("{model}#{}", d.part))
            ));
            s.push_str(&format!(
                "  {} [label={}];\n",
                dot_quote(&format!("{model}#{}", d.part)),
                dot_quote(&d.part)
            ));
        }
        let target = d.path.as_deref().unwrap_or(&d.resource);
        let style = if d.path.is_some() {
            ""
        } else {
            ", style=dashed"
        };
        s.push_str(&format!(
            "  {} -> {} [label={}{style}];\n",
            dot_quote(&format!("{model}#{}", d.part)),
            dot_quote(target),
            dot_quote(d.role)
        ));
    }
    s.push_str("}\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Dep> {
        vec![
            Dep {
                part: "body".into(),
                role: "diffuse",
                resource: "a/b.(texture).xdb".into(),
                path: Some("Data.pak/a/b.(Texture).bin".into()),
            },
            Dep {
                part: "body".into(),
                role: "bump",
                resource: "a/n.(texture).xdb".into(),
                path: None,
            },
            Dep {
                part: "hair".into(),
                role: "diffuse",
                resource: "a/h.(texture).xdb".into(),
                path: None,
            },
        ]
    }

    #[test]
    fn text_json_and_dot_list_every_reference() {
        let d = sample();
        let t = deps_text("m.(Geometry).bin", &d);
        assert!(t.contains("  body\n") && t.contains("  hair\n"));
        assert!(t.contains("bump: a/n.(texture).xdb -> (not found in the archives)"));
        let j: serde_json::Value = serde_json::from_str(&deps_json("m", &d)).expect("json");
        assert_eq!(j["textures"].as_array().map(Vec::len), Some(3));
        assert_eq!(j["textures"][0]["path"], "Data.pak/a/b.(Texture).bin");
        let g = deps_dot("m", &d);
        assert!(g.starts_with("digraph deps {") && g.trim_end().ends_with('}'));
        assert_eq!(g.matches("style=dashed").count(), 2);
        assert!(deps_text("m", &[]).contains("(no textures)"));
    }
}
