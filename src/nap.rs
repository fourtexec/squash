//! Parse and validate plugin archives without extracting or executing them.

use crate::zip::{self, ZipArchive};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub entry: String,
    pub min_squash: Option<String>,
}

pub fn is_valid_plugin_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 64 {
        return false;
    }
    if name.starts_with('.') || name.starts_with('-') || name.contains("..") {
        return false;
    }
    name.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn unquote_toml_value(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok(String::new());
    }
    if let Some(inner) = s.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = inner.chars();
        let mut closed = false;
        while let Some(c) = chars.next() {
            if c == '"' {
                closed = true;
                break;
            }
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => return Err("unterminated escape in plugin.toml".into()),
                }
            } else {
                out.push(c);
            }
        }
        if !closed {
            return Err("unterminated double-quoted string in plugin.toml".into());
        }
        let trailing = chars.as_str().trim();
        if !trailing.is_empty() && !trailing.starts_with('#') {
            return Err(format!(
                "unexpected trailing text `{}` in plugin.toml",
                trailing
            ));
        }
        return Ok(out);
    }
    if let Some(inner) = s.strip_prefix('\'') {
        let Some((body, trailing)) = inner.split_once('\'') else {
            return Err("unterminated single-quoted string in plugin.toml".into());
        };
        let trailing = trailing.trim();
        if !trailing.is_empty() && !trailing.starts_with('#') {
            return Err(format!(
                "unexpected trailing text `{}` in plugin.toml",
                trailing
            ));
        }
        return Ok(body.to_string());
    }
    let bare = match s.find('#') {
        Some(i) => s[..i].trim(),
        None => s,
    };
    Ok(bare.to_string())
}

pub fn parse_manifest(text: &str, fallback_name: &str) -> Result<PluginManifest, String> {
    let mut name: Option<String> = None;
    let mut version = String::from("0.0.0");
    let mut entry = String::new();
    let mut min_squash: Option<String> = None;
    let mut legacy_min: Option<String> = None;
    let mut in_plugin_section = true;
    let mut skip_multiline_quote: Option<&str> = None;
    let mut skip_bracket_depth: usize = 0;

    for (idx, raw_line) in text.lines().enumerate() {
        if let Some(delim) = skip_multiline_quote {
            if raw_line.contains(delim) {
                skip_multiline_quote = None;
            }
            continue;
        }
        if skip_bracket_depth > 0 {
            let mut in_dq = false;
            let mut in_sq = false;
            let mut esc = false;
            for b in raw_line.bytes() {
                if in_dq {
                    if esc {
                        esc = false;
                    } else if b == b'\\' {
                        esc = true;
                    } else if b == b'"' {
                        in_dq = false;
                    }
                    continue;
                }
                if in_sq {
                    if b == b'\'' {
                        in_sq = false;
                    }
                    continue;
                }
                match b {
                    b'"' => in_dq = true,
                    b'\'' => in_sq = true,
                    b'#' => break,
                    b'[' => skip_bracket_depth += 1,
                    b']' => skip_bracket_depth = skip_bracket_depth.saturating_sub(1),
                    _ => {}
                }
            }
            continue;
        }

        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let Some((section_raw, trailing)) = rest.split_once(']') else {
                return Err(format!(
                    "plugin.toml:{}: unterminated section header",
                    idx + 1
                ));
            };
            let trailing = trailing.trim();
            if !trailing.is_empty() && !trailing.starts_with('#') {
                return Err(format!(
                    "plugin.toml:{}: unexpected trailing content after section header",
                    idx + 1
                ));
            }
            let section = section_raw.trim();
            in_plugin_section = section == "plugin";
            continue;
        }
        if !in_plugin_section {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("plugin.toml:{}: expected `key = value`", idx + 1));
        };
        let key = k.trim();
        let v_trim = v.trim();
        let known = matches!(
            key,
            "name" | "version" | "entry" | "main" | "min_squash" | "min_nash"
        );
        if !known {
            if let Some(rest) = v_trim.strip_prefix("\"\"\"") {
                if !rest.contains("\"\"\"") {
                    skip_multiline_quote = Some("\"\"\"");
                }
                continue;
            }
            if let Some(rest) = v_trim.strip_prefix("'''") {
                if !rest.contains("'''") {
                    skip_multiline_quote = Some("'''");
                }
                continue;
            }
            if v_trim.starts_with('[') {
                let mut depth = 0usize;
                let mut in_dq = false;
                let mut in_sq = false;
                let mut esc = false;
                for b in v_trim.bytes() {
                    if in_dq {
                        if esc {
                            esc = false;
                        } else if b == b'\\' {
                            esc = true;
                        } else if b == b'"' {
                            in_dq = false;
                        }
                        continue;
                    }
                    if in_sq {
                        if b == b'\'' {
                            in_sq = false;
                        }
                        continue;
                    }
                    match b {
                        b'"' => in_dq = true,
                        b'\'' => in_sq = true,
                        b'#' => break,
                        b'[' => depth += 1,
                        b']' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
                skip_bracket_depth = depth;
                continue;
            }
        }
        let val = unquote_toml_value(v).map_err(|e| format!("plugin.toml:{}: {}", idx + 1, e))?;
        match key {
            "name" => name = Some(val),
            "version" => {
                if has_ctrl_or_tab(&val) {
                    return Err(format!(
                        "plugin.toml:{}: version contains invalid control characters",
                        idx + 1
                    ));
                }
                version = val;
            }
            "entry" | "main" => {
                if has_ctrl_or_tab(&val) {
                    return Err(format!(
                        "plugin.toml:{}: entry contains invalid control characters",
                        idx + 1
                    ));
                }
                entry = val;
            }
            "min_squash" | "min_nash" => {
                if has_ctrl_or_tab(&val) {
                    return Err(format!(
                        "plugin.toml:{}: min_squash contains invalid control characters",
                        idx + 1
                    ));
                }
                if !val.is_empty() {
                    if key == "min_squash" {
                        min_squash = Some(val);
                    } else {
                        legacy_min = Some(val);
                    }
                }
            }
            _ => {}
        }
    }

    let resolved_name = name
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    if !is_valid_plugin_name(&resolved_name) {
        return Err(format!(
            "invalid plugin name `{}` (use ASCII letters, digits, `-`, `_`, `.`)",
            resolved_name
        ));
    }

    if !entry.is_empty() {
        let (clean, is_dir) = zip::sanitize_entry_name(&entry)?;
        if is_dir || clean.is_empty() {
            return Err(format!("invalid entry path `{}` in plugin.toml", entry));
        }
        entry = clean;
    }

    Ok(PluginManifest {
        name: resolved_name,
        version,
        entry,
        min_squash: min_squash.or(legacy_min),
    })
}

fn parse_semver(s: &str) -> Option<(Vec<u64>, bool)> {
    let trimmed = s.trim();
    let trimmed = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core, is_prerelease) = match without_build.split_once('-') {
        Some((c, pre)) => (c, !pre.is_empty()),
        None => (without_build, false),
    };
    if core.is_empty() {
        return None;
    }
    let parts: Option<Vec<u64>> = core
        .split('.')
        .map(|p| {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            p.parse::<u64>().ok()
        })
        .collect();
    Some((parts?, is_prerelease))
}

fn cmp_version_parts(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            std::cmp::Ordering::Equal => {}
            ord => return ord,
        }
    }
    std::cmp::Ordering::Equal
}

pub fn check_min_squash(current: &str, required: &str) -> Result<(), String> {
    if current.starts_with("dev") {
        return Ok(());
    }
    let Some((req_parts, req_pre)) = parse_semver(required) else {
        return Err(format!("invalid min_squash version `{}`", required));
    };
    let Some((cur_parts, cur_pre)) = parse_semver(current) else {
        return Ok(());
    };
    let ord = cmp_version_parts(&cur_parts, &req_parts).then_with(|| (!cur_pre).cmp(&!req_pre));
    if ord == std::cmp::Ordering::Less {
        return Err(format!(
            "plugin requires squash >= {} (running {})",
            required, current
        ));
    }
    Ok(())
}

fn fallback_name_from_path(path: &Path) -> String {
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("plugin");
    fname
        .strip_suffix(".nap.disabled")
        .or_else(|| fname.strip_suffix(".nap"))
        .or_else(|| fname.strip_suffix(".zip"))
        .unwrap_or(fname)
        .to_string()
}

pub fn inspect_nap(
    mut arch: ZipArchive,
    path: &Path,
) -> Result<(ZipArchive, PluginManifest), String> {
    arch.strip_single_root();

    let fallback = fallback_name_from_path(path);
    let manifest_entry = arch
        .get("plugin.toml")
        .or_else(|| arch.get("manifest.toml"));
    let mut manifest = match manifest_entry {
        Some(e) => {
            let text = std::str::from_utf8(&e.data)
                .map_err(|_| "plugin.toml is not valid UTF-8".to_string())?;
            parse_manifest(text, &fallback)?
        }
        None => {
            if ["init.squash", "init.nash", "init.sh"]
                .iter()
                .all(|name| arch.get(name).is_none())
            {
                return Err("not a valid .nap plugin (missing plugin.toml and init.squash)".into());
            }
            if !is_valid_plugin_name(&fallback) {
                return Err(format!(
                    "missing plugin.toml and filename `{}` is not a valid plugin name",
                    fallback
                ));
            }
            PluginManifest {
                name: fallback,
                version: "0.0.0".into(),
                entry: String::new(),
                min_squash: None,
            }
        }
    };

    if manifest.entry.is_empty() {
        if let Some(name) = ["init.squash", "init.nash", "init.sh"]
            .into_iter()
            .find(|name| arch.get(name).is_some())
        {
            manifest.entry = name.into();
        } else {
            return Err("plugin archive is missing entry script `init.squash`".into());
        }
    } else if arch.get(&manifest.entry).is_none() {
        return Err(format!(
            "plugin entry script `{}` not found in archive",
            manifest.entry
        ));
    }

    Ok((arch, manifest))
}

#[inline]
pub fn has_ctrl_or_tab(s: &str) -> bool {
    s.bytes()
        .any(|b| b == b'\t' || b == b'\n' || b == b'\r' || b == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parsing_and_validation() {
        let text = "\
# comment
[plugin]
name = \"bookmarks\"
version = \"1.2.0\"
entry = \"init.squash\"
min_squash = \"1.0.0\"
";
        let m = parse_manifest(text, "fallback").unwrap();
        assert_eq!(m.name, "bookmarks");
        assert_eq!(m.version, "1.2.0");
        assert_eq!(m.entry, "init.squash");
        assert_eq!(m.min_squash.as_deref(), Some("1.0.0"));

        assert!(parse_manifest("name = \"../evil\"\n", "x").is_err());
        assert!(parse_manifest("entry = \"../init.squash\"\n", "ok").is_err());
        assert!(parse_manifest("name = \"good-plugin_1.0\"\n", "x").is_ok());
    }

    #[test]
    fn min_squash_semver_checks() {
        assert!(check_min_squash("1.0.1", "1.0.0").is_ok());
        assert!(check_min_squash("1.0.1", "1.0.1").is_ok());
        assert!(check_min_squash("1.0.1", "1.1.0").is_err());
        assert!(check_min_squash("1.0.1", "2.0.0").is_err());
        assert!(check_min_squash("dev12", "9.9.9").is_ok());
    }
}
