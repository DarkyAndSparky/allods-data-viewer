//! `adv batch`: many commands from one plan file, run one after another.
//!
//! A plan is JSON: `{"vars": {"CLIENT": "C:\\Games\\Allods"}, "steps": [{"name": "check",
//! "args": ["verify", "${CLIENT}"]}, ["manifest", "check", "m.json"]]}`. A step is a list of
//! words (as typed after `adv`) or an object with `args` and an optional `name`. `${NAME}` in a
//! word is replaced by a variable of the plan (or, when the plan has none of that name, by the
//! environment variable). A step cannot be `batch` itself.

use std::io::Write;
use std::path::Path;

/// One step of a plan.
#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    /// Shown in the report; the first words of the command when the plan gives none.
    pub name: String,
    /// The words after `adv`, variables already replaced.
    pub args: Vec<String>,
}

/// Replaces `${NAME}` in `word`.
fn expand(word: &str, vars: &serde_json::Map<String, serde_json::Value>) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = word;
    while let Some(i) = rest.find("${") {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 2..];
        let end = tail
            .find('}')
            .ok_or_else(|| format!("{word:?}: `${{` is not closed"))?;
        let name = &tail[..end];
        let value = match vars.get(name) {
            Some(v) => v
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("variable {name} must be text"))?,
            None => {
                std::env::var(name).map_err(|_| format!("{word:?}: variable {name} is not set"))?
            }
        };
        out.push_str(&value);
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Reads a plan.
///
/// # Errors
/// A message naming the step or word that is wrong.
pub fn parse_plan(text: &str) -> Result<Vec<Step>, String> {
    let doc: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("plan is not JSON: {e}"))?;
    let empty = serde_json::Map::new();
    let (vars, steps) = match &doc {
        serde_json::Value::Array(a) => (&empty, a),
        serde_json::Value::Object(o) => (
            o.get("vars")
                .and_then(serde_json::Value::as_object)
                .unwrap_or(&empty),
            o.get("steps")
                .and_then(serde_json::Value::as_array)
                .ok_or("plan has no \"steps\" list")?,
        ),
        _ => return Err("plan must be a list of steps or an object with \"steps\"".into()),
    };
    let mut out = Vec::new();
    for (n, step) in steps.iter().enumerate() {
        let at = n + 1;
        let (name, words) = match step {
            serde_json::Value::Array(w) => (None, w),
            serde_json::Value::Object(o) => (
                o.get("name")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                o.get("args")
                    .and_then(serde_json::Value::as_array)
                    .ok_or(format!("step {at}: no \"args\" list"))?,
            ),
            _ => return Err(format!("step {at}: must be a list of words or an object")),
        };
        let args = words
            .iter()
            .map(|w| {
                w.as_str()
                    .ok_or(format!("step {at}: every word must be text"))
                    .and_then(|w| expand(w, vars).map_err(|e| format!("step {at}: {e}")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        match args.first().map(String::as_str) {
            None => return Err(format!("step {at}: no command")),
            Some("batch") => return Err(format!("step {at}: a plan cannot run `batch`")),
            _ => {}
        }
        let name =
            name.unwrap_or_else(|| args.iter().take(2).cloned().collect::<Vec<_>>().join(" "));
        out.push(Step { name, args });
    }
    Ok(out)
}

/// Runs the plan: prints `[n/N] name`, the output of the step and `-> exit code`. Stops at the
/// first step that does not exit 0 unless `keep_going`; `dry_run` only lists the steps.
///
/// # Errors
/// A message when the plan cannot be read.
pub fn run_batch(
    plan: &Path,
    keep_going: bool,
    dry_run: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    let text = std::fs::read_to_string(plan).map_err(|e| format!("{}: {e}", plan.display()))?;
    let steps = parse_plan(&text)?;
    let total = steps.len();
    let mut failed = 0usize;
    for (i, step) in steps.iter().enumerate() {
        let _ = writeln!(out, "[{}/{total}] {}", i + 1, step.name);
        if dry_run {
            let _ = writeln!(out, "  adv {}", step.args.join(" "));
            continue;
        }
        let code = match crate::run_args(step.args.clone(), out, err) {
            Ok(c) => c,
            Err(e) => {
                let _ = writeln!(err, "error: {e}");
                1
            }
        };
        let _ = writeln!(out, "  -> {code}");
        if code != 0 {
            failed += 1;
            if !keep_going {
                let _ = writeln!(
                    out,
                    "Stopped at step {} of {total} (use --keep-going to run the rest)",
                    i + 1
                );
                return Ok(1);
            }
        }
    }
    let _ = writeln!(out, "{} step(s), {failed} failed", total);
    Ok(u8::from(failed > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_expand_variables_and_refuse_bad_steps() {
        let plan = r#"{"vars":{"D":"/data"},"steps":[{"name":"a","args":["verify","${D}/x.pak"]},["hex","dump","${D}/y"]]}"#;
        let steps = parse_plan(plan).expect("plan");
        assert_eq!(steps[0].name, "a");
        assert_eq!(steps[0].args, ["verify", "/data/x.pak"]);
        assert_eq!(steps[1].name, "hex dump");
        assert!(
            parse_plan(r#"[["batch","x"]]"#)
                .unwrap_err()
                .contains("cannot run")
        );
        assert!(
            parse_plan(r#"[["verify","${NO_SUCH_VARIABLE_ADV}"]]"#)
                .unwrap_err()
                .contains("not set")
        );
        assert!(parse_plan(r#"[[]]"#).is_err());
        assert!(parse_plan("{}").is_err());
        assert!(parse_plan("not json").is_err());
    }
}
