//! End-to-end sq tests. Use a private HOME and substitute curl for offline releases.
use std::env;
use std::fs::{self, Permissions};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        Self::named("sq test")
    }

    fn named(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("{label}-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn sq(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_sq"));
        cmd.env_clear()
            .env("HOME", &self.0)
            .env("PATH", &self.0)
            .env(
                "ASSET",
                format!("squash-{}-{}", env::consts::OS, env::consts::ARCH),
            );
        cmd
    }

    fn fake_curl(&self) {
        let path = self.0.join("curl");
        fs::write(&path, r#"#!/bin/sh
for arg do url=$arg; done
case "$url" in
  https://api.github.com/repos/fourtexec/squash/releases/latest)
    echo '{"tag_name":"v1.0.1","draft":false,"assets":[{"name":"nash-linux-x86_64"}]}' ;;
  https://api.github.com/repos/fourtexec/squash/releases\?per_page=*|https://api.github.com/repos/fourtexec/squash/releases/tags/dev7)
    digest=9f2e9e330b3bb5ca6cad170a76bf8f1769a69359a2907ce0cb4dcfbe02a15f76
    if [ "$BAD_DIGEST" ]; then digest=x; fi
    release=$(printf '{"tag_name":"dev7","draft":false,"assets":[{"name":"%s","digest":"sha256:%s"}]}' "$ASSET" "$digest")
    case "$url" in
      */tags/dev7) echo "$release" ;;
      *) printf '[{"tag_name":"dev8","draft":true},%s]' "$release" ;;
    esac ;;
  https://github.com/fourtexec/squash/releases/download/dev7/"$ASSET")
    if [ "$FAIL" ]; then exit 22; fi
    if [ "$CORRUPT" ]; then echo truncated; else printf '#!/bin/sh\necho squash dev7\n'; fi ;;
  https://raw.githubusercontent.com/fourtexec/squash-packages/main/manifest.yaml)
    echo 'remotemainfolder: "packages"' ;;
  https://raw.githubusercontent.com/fourtexec/squash-packages/main/packages/bookmarks/manifest.yaml)
    printf "versions:\\n  latest: '%s'\\ninfo:\\n  package: %s # registry name\\n" "${LATEST:-1.0.0}" "${PACKAGE:-bookmarks}" ;;
  https://raw.githubusercontent.com/fourtexec/squash-packages/main/packages/bookmarks/1.0.0/bookmarks.nap|https://raw.githubusercontent.com/fourtexec/squash-packages/main/packages/bookmarks/2.0.0/bookmarks.nap)
    echo "$url" > "$HOME/request"
    if [ "$FAIL" ]; then exit 22; fi
    /bin/cat examples/plugins/bookmarks.nap ;;
  https://plugins.example/test.nap) /bin/cat examples/plugins/bookmarks.nap ;;
  *) exit 2 ;;
esac
"#).unwrap();
        fs::set_permissions(path, Permissions::from_mode(0o700)).unwrap();
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ok(cmd: &mut Command) -> Output {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

#[test]
fn install_update_and_no_op() {
    let tmp = Sandbox::new();
    tmp.fake_curl();
    let dest = tmp.0.join(".local/bin/squash");
    assert!(!tmp.sq().arg("update").output().unwrap().status.success());
    ok(tmp.sq().arg("install"));
    assert_eq!(
        ok(Command::new(&dest).arg("--version")).stdout,
        b"squash dev7\n"
    );
    assert!(!tmp.sq().arg("install").output().unwrap().status.success());
    let out = ok(tmp.sq().args(["update", "dev7"]).env("FAIL", "1"));
    assert!(String::from_utf8_lossy(&out.stdout).contains("up to date"));
    fs::write(&dest, b"old").unwrap();
    ok(tmp.sq().args(["update", "dev"]));
    assert_eq!(
        ok(Command::new(&dest).arg("--version")).stdout,
        b"squash dev7\n"
    );
}

#[test]
fn failed_updates_leave_previous_install_untouched() {
    let tmp = Sandbox::new();
    tmp.fake_curl();
    let bin = tmp.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let dest = bin.join("squash");
    fs::write(&dest, b"previous").unwrap();
    for error in ["CORRUPT", "BAD_DIGEST", "FAIL"] {
        let out = tmp
            .sq()
            .args(["update", "--prefix"])
            .arg(&tmp.0)
            .env(error, "1")
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert_eq!(fs::read(&dest).unwrap(), b"previous");
        assert_eq!(fs::read_dir(&bin).unwrap().count(), 1);
    }
    fs::remove_file(&dest).unwrap();
    symlink(tmp.0.join("other"), &dest).unwrap();
    assert!(!tmp
        .sq()
        .args(["update", "--prefix"])
        .arg(&tmp.0)
        .output()
        .unwrap()
        .status
        .success());
    assert!(dest.is_symlink());
}

#[test]
fn install_by_manifest_name_then_load_in_squash() {
    let tmp = Sandbox::new();
    let archive = tmp.0.join("renamed.nap");
    let dir = tmp.0.join("custom");
    fs::copy("examples/plugins/bookmarks.nap", &archive).unwrap();
    let install = || {
        let mut cmd = tmp.sq();
        cmd.env("SQUASH_PLUGINS_DIR", &dir)
            .env("SQUASH_DATA_DIR", &tmp.0)
            .args(["plugin", "install"])
            .arg(&archive);
        cmd
    };
    ok(&mut install());
    let dest = dir.join("bookmarks.nap");
    assert_eq!(
        fs::metadata(&dest).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!dir.join(".cache").exists());
    assert!(!install().output().unwrap().status.success());
    fs::write(&archive, b"bad zip").unwrap();
    assert!(!install().arg("--force").output().unwrap().status.success());
    let out = ok(Command::new(env!("CARGO_BIN_EXE_squash"))
        .env("HOME", &tmp.0)
        .env("SQUASH_PLUGINS_DIR", &dir)
        .env("SQUASH_DATA_DIR", &tmp.0)
        .env_remove("SQUASH_NO_PLUGINS")
        .args(["-i", "-c", "type mark"]));
    assert!(String::from_utf8_lossy(&out.stdout).contains("mark is a function"));
}

#[test]
fn plugin_sources_and_data_paths() {
    let tmp = Sandbox::new();
    tmp.fake_curl();
    ok(tmp.sq().args(["plugin", "install", "bookmarks"]));
    assert!(tmp
        .0
        .join(".local/share/squash/plugins/bookmarks.nap")
        .is_file());
    assert_eq!(
        fs::read_to_string(tmp.0.join("request")).unwrap().trim(),
        "https://raw.githubusercontent.com/fourtexec/squash-packages/main/packages/bookmarks/1.0.0/bookmarks.nap"
    );
    let dir = tmp.0.join("squash/plugins");
    ok(tmp
        .sq()
        .env("XDG_DATA_HOME", &tmp.0)
        .args(["install", "examples/plugins/bookmarks.nap"]));
    fs::rename(
        dir.join("bookmarks.nap"),
        dir.join("bookmarks.nap.disabled"),
    )
    .unwrap();
    assert!(!tmp
        .sq()
        .env("XDG_DATA_HOME", &tmp.0)
        .args(["plugin", "install", "bookmarks", "--force"])
        .output()
        .unwrap()
        .status
        .success());
    assert!(!dir.join("bookmarks.nap").exists());
    ok(tmp.sq().env("SQUASH_DATA_DIR", &tmp.0).args([
        "plugin",
        "install",
        "https://plugins.example/test.nap",
    ]));
    assert!(tmp.0.join("plugins/bookmarks.nap").is_file());
    assert!(!tmp
        .sq()
        .args(["plugin", "install", "http://plugins.example/test.nap"])
        .output()
        .unwrap()
        .status
        .success());
}

#[test]
fn registry_failures_never_replace_an_installed_plugin() {
    let tmp = Sandbox::new();
    tmp.fake_curl();
    let dest = tmp.0.join("bookmarks.nap");
    fs::write(&dest, b"previous").unwrap();
    for (key, value, message) in [
        ("FAIL", "1", "download failed"),
        ("PACKAGE", "other", "package name"),
        ("LATEST", "../escape", "invalid or duplicate latest"),
        ("LATEST", "2.0.0", "does not match bookmarks 2.0.0"),
    ] {
        let out = tmp
            .sq()
            .env("SQUASH_PLUGINS_DIR", &tmp.0)
            .env(key, value)
            .args(["plugin", "install", "bookmarks", "--force"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains(message),
            "{stderr}"
        );
        assert_eq!(fs::read(&dest).unwrap(), b"previous");
    }
}

fn login_sandbox() -> Sandbox {
    let tmp = Sandbox::named("sq-login");
    tmp.fake_curl();
    // PATH contains only these stand-ins. No account or system files are touched.
    for (name, script) in [
        (
            "sudo",
            r#"#!/bin/sh
[ "$*" = "-- /usr/bin/tee -a /etc/shells" ] || exit 2
[ -z "$DENY" ] || exit 1
/bin/cat > "$HOME/registered"
"#,
        ),
        (
            "chsh",
            r#"#!/bin/sh
[ "$#" -eq 2 ] && [ "$1" = "-s" ] || exit 2
printf '%s' "$2" > "$HOME/changed"
[ -z "$REJECT" ]
"#,
        ),
    ] {
        let path = tmp.0.join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o700)).unwrap();
    }
    tmp
}

#[test]
fn switch_on_install_and_existing_prefix() {
    let tmp = login_sandbox();
    let prefix = tmp.0.join("tools");
    ok(tmp
        .sq()
        .args(["install", "--chsh", "--prefix"])
        .arg(&prefix));
    let dest = prefix.join("bin/squash").canonicalize().unwrap();
    let changed = tmp.0.join("changed");
    assert_eq!(
        fs::read_to_string(&changed).unwrap(),
        dest.to_str().unwrap()
    );
    if !cfg!(target_os = "android") {
        assert_eq!(
            fs::read_to_string(tmp.0.join("registered")).unwrap().trim(),
            dest.to_str().unwrap()
        );
    }
    fs::remove_file(&changed).unwrap();
    ok(tmp.sq().args(["update", "--prefix"]).arg(&prefix));
    assert!(!changed.exists());
    ok(tmp.sq().args(["chsh", "--prefix"]).arg(&prefix));
    assert!(changed.exists());
}

#[test]
fn skip_switch_and_recover_after_failure() {
    let tmp = login_sandbox();
    let shell = tmp.0.join(".local/bin/squash");
    let changed = tmp.0.join("changed");
    assert!(!tmp
        .sq()
        .args(["install", "--chsh", "--no-chsh"])
        .output()
        .unwrap()
        .status
        .success());
    assert!(!shell.exists());
    ok(tmp.sq().args(["install", "--no-chsh"]));
    assert!(!changed.exists());
    if !cfg!(target_os = "android") {
        let denied = tmp.sq().arg("chsh").env("DENY", "1").output().unwrap();
        assert!(!denied.status.success());
        assert!(!changed.exists());
    }
    let rejected = tmp
        .sq()
        .args(["update", "--chsh"])
        .env("REJECT", "1")
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("sq chsh"));
    assert_eq!(
        ok(Command::new(&shell).arg("--version")).stdout,
        b"squash dev7\n"
    );
    ok(tmp.sq().arg("chsh"));
}

#[test]
fn unattended_install_and_invalid_shell_do_not_change_accounts() {
    let tmp = login_sandbox();
    ok(tmp.sq().arg("install"));
    assert!(!tmp.0.join("changed").exists());
    let shell = tmp.0.join(".local/bin/squash");
    fs::write(&shell, b"#!/bin/sh\necho other\n").unwrap();
    assert!(!tmp.sq().arg("chsh").output().unwrap().status.success());
    assert!(!tmp.0.join("registered").exists());
    assert!(!tmp.0.join("changed").exists());
}
