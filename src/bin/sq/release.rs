//! Select published Squash assets and verify GitHub's release digest before installation.
use super::json::{parse_json, Json};
use super::sha256::Sha256;
use super::{bounded_read, download, publish};
use std::env::consts::{ARCH, OS};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const API: &str = "https://api.github.com/repos/fourtexec/squash/releases";
const RELEASES: &str = "https://github.com/fourtexec/squash/releases/download";
const MAX_BINARY: usize = 64 * 1024 * 1024;

fn metadata(endpoint: &str) -> Result<Json, String> {
    let bytes = download(&format!("{API}{endpoint}"), 4 * 1024 * 1024)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    parse_json(text).ok_or_else(|| "invalid GitHub release metadata".into())
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn valid_tag(tag: &str) -> bool {
    tag.strip_prefix('v')
        .is_some_and(|v| v.split('.').all(digits))
        || tag.strip_prefix("dev").is_some_and(digits)
}

fn asset<'a>(release: &'a Json, name: &str) -> Option<&'a Json> {
    release
        .arr("assets")
        .iter()
        .find(|a| a.str("name") == Some(name))
}

fn resolve(target: Option<&str>, name: &str) -> Result<(String, String), String> {
    let release = match target {
        None | Some("squash" | "stable") => {
            let stable = metadata("/latest")?;
            // Releases predating the rename contain only Nash binaries.
            if target != Some("stable") && asset(&stable, name).is_none() {
                eprintln!("No stable {name} yet. Looking for a development build.");
                return resolve(Some("dev"), name);
            }
            stable
        }
        Some("dev") => {
            let Json::Arr(items) = metadata("?per_page=20")? else {
                return Err("expected a list of GitHub releases".into());
            };
            items
                .into_iter()
                .filter(|r| r.get("draft") == Some(&Json::Bool(false)) && asset(r, name).is_some())
                .filter_map(|r| {
                    let n = r
                        .str("tag_name")?
                        .strip_prefix("dev")?
                        .parse::<u64>()
                        .ok()?;
                    Some((n, r))
                })
                .max_by_key(|(n, _)| *n)
                .map(|(_, r)| r)
                .ok_or_else(|| format!("no recent development release for {name}"))?
        }
        Some(tag) if valid_tag(tag) => {
            let release = metadata(&format!("/tags/{tag}"))?;
            if release.str("tag_name") != Some(tag) {
                return Err(format!("expected release {tag}"));
            }
            release
        }
        Some(tag) => {
            return Err(format!(
                "invalid release {tag:?}, expected stable, dev, vX.Y.Z or devN"
            ))
        }
    };
    let tag = release
        .str("tag_name")
        .filter(|s| valid_tag(s))
        .ok_or("invalid release tag")?;
    if release.get("draft") != Some(&Json::Bool(false)) {
        return Err("expected a published release".into());
    }
    let binary =
        asset(&release, name).ok_or_else(|| format!("release {tag} does not include {name}"))?;
    let digest = binary
        .str("digest")
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| format!("missing or invalid SHA-256 for {name}"))?;
    Ok((tag.to_string(), digest.to_ascii_lowercase()))
}

fn sha256(bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(bytes);
    hash.finalize_hex()
}

pub fn install(dest: &Path, update: bool, target: Option<&str>) -> Result<(), String> {
    match fs::symlink_metadata(dest) {
        Ok(meta) if !meta.is_file() => {
            return Err(format!("{} is not a regular file", dest.display()))
        }
        Ok(_) if !update => {
            return Err(format!("{} already exists, use sq update", dest.display()))
        }
        Ok(_) => (),
        Err(e) if e.kind() == ErrorKind::NotFound && !update => (),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(format!(
                "{} is missing, run sq install first",
                dest.display()
            ))
        }
        Err(e) => return Err(format!("{}: {e}", dest.display())),
    }
    let name = format!("squash-{OS}-{ARCH}");
    let (tag, expected) = resolve(target, &name)?;
    if update {
        let file = File::open(dest).map_err(|e| e.to_string())?;
        let executable = file
            .metadata()
            .map_err(|e| e.to_string())?
            .permissions()
            .mode()
            & 0o100
            != 0;
        if executable && sha256(&bounded_read(file, MAX_BINARY)?) == expected {
            println!("Squash {tag} is already up to date.");
            return Ok(());
        }
    }
    let bytes = download(&format!("{RELEASES}/{tag}/{name}"), MAX_BINARY)?;
    if bytes.is_empty() || sha256(&bytes) != expected {
        return Err(format!("SHA-256 verification failed for {name}"));
    }
    publish(dest, &bytes, 0o755, update).map_err(|e| format!("{}: {e}", dest.display()))?;
    println!("Installed Squash {tag} at {}", dest.display());
    Ok(())
}
