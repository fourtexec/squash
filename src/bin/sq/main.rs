//! Per-user Squash installer. Never source a plugin during installation.
mod json;
mod login;
mod registry;
mod release;
mod sha256;

use squash::nap::{inspect_nap, is_valid_plugin_name};
use squash::zip::{ZipArchive, MAX_TOTAL_SIZE};
use std::env;
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "\
Usage:
  sq install [stable|dev|TAG] [--prefix DIR] [--chsh|--no-chsh]
  sq update  [stable|dev|TAG] [--prefix DIR] [--chsh]
  sq chsh [--prefix DIR]
  sq plugin install <NAME|FILE.nap|HTTPS-URL> [--force]
  sq install FILE.nap
  sq --version

Install or update DIR/bin/squash (default DIR is ~/.local).
Interactive installs offer to make Squash your login shell.
Use --chsh to switch without the sq prompt, or --no-chsh to skip.
Run sq chsh to switch an existing installation.
Prefer stable Squash releases, falling back to development builds.
Named plugins come from github.com/fourtexec/squash-packages.
Only install trusted plugins. They run in new interactive sessions.";

fn nonempty(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn home() -> Result<PathBuf, String> {
    nonempty("HOME").ok_or_else(|| "HOME is unset".into())
}

fn plugins_dir() -> Result<PathBuf, String> {
    if let Some(path) = nonempty("SQUASH_PLUGINS_DIR") {
        return Ok(path);
    }
    let data = match (nonempty("SQUASH_DATA_DIR"), nonempty("XDG_DATA_HOME")) {
        (Some(dir), _) => dir,
        (_, Some(dir)) => dir.join("squash"),
        _ => home()?.join(".local/share/squash"),
    };
    Ok(data.join("plugins"))
}

fn bounded_read(reader: impl Read, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err(format!("input exceeds {limit} bytes"));
    }
    Ok(bytes)
}

fn download(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("only HTTPS downloads are supported".into());
    }
    let mut child = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--globoff",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "120",
            "--max-filesize",
            &limit.to_string(),
            "--",
            url,
        ])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run curl: {e}"))?;
    let bytes = bounded_read(child.stdout.take().unwrap(), limit);
    if bytes.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let bytes = bytes?;
    if !status.success() {
        return Err(format!("download failed ({status})"));
    }
    Ok(bytes)
}

// Stage on the destination filesystem. A hard link publishes a new file
// without a check-then-overwrite race, and rename replaces it on update.
fn publish(path: &Path, bytes: &[u8], mode: u32, replace: bool) -> io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut random = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    let temp = dir.join(format!(".sq-{:032x}", u128::from_ne_bytes(random)));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.set_permissions(Permissions::from_mode(mode))?;
        file.sync_all()?;
        drop(file);
        if replace {
            fs::rename(&temp, path)
        } else {
            fs::hard_link(&temp, path)
        }
    })();
    if !replace || result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn plugin(source: &str, force: bool) -> Result<(), String> {
    let mut expected_version = None;
    let (path, bytes) = if is_valid_plugin_name(source) && !source.contains('.') {
        let (version, bytes) = registry::fetch(source)
            .map_err(|e| format!("cannot fetch {source} from fourtexec/squash-packages: {e}"))?;
        expected_version = Some(version);
        (Path::new(source), bytes)
    } else if source.contains("://") {
        let name = source.split(['?', '#']).next().unwrap();
        (Path::new(name), download(source, MAX_TOTAL_SIZE)?)
    } else {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(source)
            .map_err(|e| format!("{source}: {e}"))?;
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err("expected a regular plugin archive".into());
        }
        (Path::new(source), bounded_read(file, MAX_TOTAL_SIZE)?)
    };
    let (_, manifest) = inspect_nap(ZipArchive::from_bytes(&bytes)?, path)?;
    if let Some(version) = expected_version {
        if manifest.name != source || manifest.version != version {
            return Err(format!(
                "downloaded plugin does not match {source} {version}"
            ));
        }
    }
    let dir = plugins_dir()?;
    let dest = dir.join(format!("{}.nap", manifest.name));
    let disabled = dir.join(format!("{}.nap.disabled", manifest.name));
    if disabled.try_exists().map_err(|e| e.to_string())? {
        return Err(format!(
            "{} is disabled, move or remove {} first",
            manifest.name,
            disabled.display()
        ));
    }
    publish(&dest, &bytes, 0o600, force).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            format!(
                "{} already exists, use --force to replace it",
                dest.display()
            )
        } else {
            format!("{}: {e}", dest.display())
        }
    })?;
    println!(
        "Installed {} {} at {}",
        manifest.name,
        manifest.version,
        dest.display()
    );
    if let Some(min) = manifest.min_squash {
        println!("Requires Squash >= {min}");
    }
    println!("Start a new interactive Squash session to load it.");
    Ok(())
}

fn run() -> Result<(), String> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| "arguments must be valid UTF-8")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let mut prefix = None;
    let mut target = None;
    let mut change_shell = None;
    match words.as_slice() {
        [] | ["help" | "-h" | "--help"] => println!("{USAGE}"),
        ["-V" | "--version"] => println!("sq {}", squash::version()),
        ["plugin", "install", src] if !src.starts_with('-') => return plugin(src, false),
        ["install", src] if src.ends_with(".nap") || src.contains("://") => {
            return plugin(src, false)
        }
        ["plugin", "install", "--force", src] | ["plugin", "install", src, "--force"]
            if !src.starts_with('-') =>
        {
            return plugin(src, true)
        }
        [action @ ("install" | "update" | "chsh"), rest @ ..] => {
            let action = *action;
            let mut it = rest.iter().copied();
            while let Some(arg) = it.next() {
                match arg {
                    "--prefix" if prefix.is_none() => {
                        let dir = it
                            .next()
                            .filter(|d| !d.is_empty() && !d.starts_with('-'))
                            .ok_or("--prefix requires a directory")?;
                        prefix = Some(PathBuf::from(dir));
                    }
                    "--chsh" if action != "chsh" && change_shell.is_none() => {
                        change_shell = Some(true)
                    }
                    "--no-chsh" if action == "install" && change_shell.is_none() => {
                        change_shell = Some(false)
                    }
                    s if action != "chsh" && !s.starts_with('-') && target.is_none() => {
                        target = Some(s)
                    }
                    _ => return Err(format!("unexpected argument {arg:?}\n{USAGE}")),
                }
            }
            let prefix = match prefix {
                Some(dir) => dir,
                None => home()?.join(".local"),
            };
            let dest = prefix.join("bin/squash");
            if action == "chsh" {
                return login::change(&dest);
            }
            release::install(&dest, action == "update", target)?;
            let switch = match change_shell {
                Some(choice) => choice,
                None => action == "install" && login::offer(&dest)?,
            };
            if switch {
                login::change(&dest).map_err(|e| format!(
                    "Squash is installed, but login shell setup failed: {e}. Retry with sq chsh using the same prefix"
                ))?;
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sq: {e}");
            ExitCode::FAILURE
        }
    }
}
