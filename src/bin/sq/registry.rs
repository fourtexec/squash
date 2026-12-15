//! Named plugins in fourtexec/squash-packages.
use super::download;
use squash::nap::is_valid_plugin_name;
use squash::zip::MAX_TOTAL_SIZE;

const ROOT: &str = "https://raw.githubusercontent.com/fourtexec/squash-packages/main";

fn manifest(dir: &str) -> Result<String, String> {
    let bytes = download(&format!("{dir}/manifest.yaml"), 128 * 1024)?;
    String::from_utf8(bytes).map_err(|_| "registry manifest is not UTF-8".into())
}

// Registry fields are simple YAML scalars, at the root or one level down.
// Only accept single, safe path components before composing download URLs.
fn field<'a>(yaml: &'a str, section: &str, key: &str) -> Result<&'a str, String> {
    let mut group = "";
    let mut value = None;
    for line in yaml.lines() {
        let line = line.split('#').next().unwrap().trim_end();
        if line.is_empty() {
            continue;
        }
        let top = !line.starts_with(char::is_whitespace);
        if top {
            group = "";
        }
        let Some((k, v)) = line.trim().split_once(':') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if top && v.is_empty() {
            group = k;
            continue;
        }
        if k != key || group != section || top != section.is_empty() {
            continue;
        }
        let raw = v
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(v);
        if !is_valid_plugin_name(raw) || value.is_some() {
            return Err(format!("invalid or duplicate {key} in registry manifest"));
        }
        value = Some(raw);
    }
    value.ok_or_else(|| format!("missing {key} in registry manifest"))
}

pub fn fetch(name: &str) -> Result<(String, Vec<u8>), String> {
    let root = manifest(ROOT)?;
    let folder = field(&root, "", "remotemainfolder")?;
    let dir = format!("{ROOT}/{folder}/{name}");
    let package = manifest(&dir)?;
    if field(&package, "info", "package")? != name {
        return Err("registry package name does not match request".into());
    }
    let version = field(&package, "versions", "latest")?;
    let url = format!("{dir}/{version}/{name}.nap");
    eprintln!("Fetching {name} {version} from fourtexec/squash-packages");
    Ok((version.to_owned(), download(&url, MAX_TOTAL_SIZE)?))
}
