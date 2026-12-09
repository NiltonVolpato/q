use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn git_commit_label() -> Option<String> {
    let sha = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())?;

    let dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .is_ok_and(|out| out.status.success() && !out.stdout.is_empty());

    Some(if dirty { format!("{sha}-dirty") } else { sha })
}

fn utc_date() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    // Howard Hinnant's civil-from-days algorithm (UTC YYYY-MM-DD).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}")
}

fn main() {
    let pkg_version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION set by cargo");
    println!("cargo:rerun-if-env-changed=PROFILE");

    if std::env::var("PROFILE").as_deref() != Ok("release") {
        println!("cargo:rustc-env=Q_VERSION={pkg_version}");
        return;
    }

    println!("cargo:rerun-if-changed=Cargo.toml");
    if let Ok(head) = std::fs::read_to_string(".git/HEAD") {
        println!("cargo:rerun-if-changed=.git/HEAD");
        if let Some(ref_path) = head.trim().strip_prefix("ref: ") {
            let full_ref = format!(".git/{ref_path}");
            if Path::new(&full_ref).exists() {
                println!("cargo:rerun-if-changed={full_ref}");
            }
        }
    }

    let date = utc_date();
    let full = git_commit_label().map_or_else(
        || format!("{pkg_version} ({date})"),
        |commit| format!("{pkg_version} ({commit} {date})"),
    );
    println!("cargo:rustc-env=Q_VERSION={full}");
}
