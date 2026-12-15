//! Change the invoking user's login shell, independently of binary updates.
use std::env;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn offer(dest: &Path) -> Result<bool, String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        eprintln!("Login shell unchanged. Run `sq chsh` with the same prefix to switch.");
        return Ok(false);
    }
    eprint!(
        "Make {} your login shell? This may require administrator access. [Y/n] ",
        dest.display()
    );
    let mut answer = String::new();
    let count = io::stdin()
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;
    Ok(count > 0
        && matches!(
            answer.trim().to_ascii_lowercase().as_str(),
            "" | "y" | "yes"
        ))
}

fn listed(shells: &str, path: &str) -> bool {
    shells
        .lines()
        .any(|line| line.split('#').next().unwrap().trim() == path)
}

fn register(path: &str) -> Result<(), String> {
    let shells =
        fs::read_to_string("/etc/shells").map_err(|e| format!("cannot read /etc/shells: {e}"))?;
    if listed(&shells, path) {
        return Ok(());
    }

    // Only the append needs elevation. Keep chsh unprivileged and never
    // interpolate a user-controlled path into a privileged command.
    eprintln!("Adding {path} to /etc/shells with sudo.");
    let mut child = Command::new("sudo")
        .args(["--", "/usr/bin/tee", "-a", "/etc/shells"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| {
            format!("cannot run sudo ({e}). Ask an administrator to add {path} to /etc/shells")
        })?;
    let prefix = if shells.is_empty() || shells.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let write = writeln!(child.stdin.take().unwrap(), "{prefix}{path}");
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() || write.is_err() {
        return Err(format!("could not add {path} to /etc/shells"));
    }
    Ok(())
}

pub fn change(dest: &Path) -> Result<(), String> {
    if env::var_os("SUDO_USER").is_some() && rustix::process::geteuid().is_root() {
        return Err("run sq chsh as your own user, without sudo".into());
    }
    let meta = fs::symlink_metadata(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
        return Err(format!("{} must be a regular executable", dest.display()));
    }
    let absolute = dest.canonicalize().map_err(|e| e.to_string())?;
    let path = absolute.to_str().ok_or("login shell path must be UTF-8")?;
    if path
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, ':' | '#' | ','))
    {
        return Err("use a shell path without spaces, control characters, ':', '#' or ','".into());
    }
    let check = Command::new(&absolute)
        .arg("--version")
        .output()
        .map_err(|e| format!("cannot start {path}: {e}"))?;
    if !check.status.success() || !check.stdout.starts_with(b"squash ") {
        return Err(format!("{path} failed the Squash version check"));
    }

    let chsh = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("chsh"))
        .find(|file| {
            file.is_file()
                && rustix::fs::access(
                    file.as_os_str().as_encoded_bytes(),
                    rustix::fs::Access::EXEC_OK,
                )
                .is_ok()
        })
        .ok_or("cannot find chsh on PATH")?;
    if !cfg!(target_os = "android") {
        register(path)?;
    }
    let status = Command::new(chsh)
        .args(["-s", path])
        .status()
        .map_err(|e| format!("cannot run chsh: {e}"))?;
    if !status.success() {
        return Err(format!("chsh failed ({status})"));
    }
    println!("Login shell set to {path}. Log out and back in to use Squash.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn matches_only_complete_active_entries() {
        let file = "# /opt/squash\n/opt/squash-old\n/usr/bin/squash  # shell\n";
        assert!(!listed(file, "/opt/squash"));
        assert!(listed(file, "/usr/bin/squash"));
    }
}
