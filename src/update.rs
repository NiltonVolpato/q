use std::io::IsTerminal as _;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use update_informer::{Check as _, registry};

/// Full version string baked at compile time (includes git SHA and build date in `--release`).
pub const FULL_VERSION: &str = env!("Q_VERSION");

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "NiltonVolpato/q";
const RELEASES_URL: &str = "https://github.com/NiltonVolpato/q/releases/latest";
const OPT_OUT_ENV: &str = "Q_NO_UPDATE_CHECK";
const DAILY_INTERVAL: Duration = Duration::from_hours(24);
const CHECK_TIMEOUT: Duration = Duration::from_secs(3);

/// Handle to a background update check spawned on startup.
pub struct UpdateHandle {
    rx: Receiver<Option<String>>,
}

impl UpdateHandle {
    /// Non-blockingly take a formatted update notice if the background check
    /// has already completed and found a newer release.
    #[must_use]
    pub fn try_take_notice(&self) -> Option<String> {
        let latest = self.rx.try_recv().ok().flatten()?;
        Some(format_update_notice(CURRENT_VERSION, &latest))
    }
}

fn is_opt_out(value: Option<&str>) -> bool {
    value.is_some_and(|raw| {
        let trimmed = raw.trim();
        !trimmed.is_empty()
            && trimmed != "0"
            && !trimmed.eq_ignore_ascii_case("false")
    })
}

fn should_check_in_background(
    is_debug: bool,
    stderr_is_tty: bool,
    opt_out_env: Option<&str>,
) -> bool {
    !is_debug && stderr_is_tty && !is_opt_out(opt_out_env)
}

fn normalize_tag(version: &str) -> String {
    let trimmed = version.trim_start_matches('v');
    format!("v{trimmed}")
}

#[must_use]
fn format_update_notice(current: &str, latest: &str) -> String {
    format!(
        "A new version of q is available: {} -> {} ({RELEASES_URL})",
        normalize_tag(current),
        normalize_tag(latest),
    )
}

fn check_with_interval(interval: Duration) -> Result<Option<String>, String> {
    let informer = update_informer::new(registry::GitHub, REPO, CURRENT_VERSION)
        .interval(interval)
        .timeout(CHECK_TIMEOUT);
    informer
        .check_version()
        .map(|opt| opt.map(|ver| ver.to_string()))
        .map_err(|err| err.to_string())
}

/// Spawn a once-a-day background GitHub release check if enabled for this run.
///
/// Returns `None` without spawning a thread in debug builds, when `stderr` is
/// not a terminal, or when `Q_NO_UPDATE_CHECK` is set.
#[must_use]
pub fn spawn_background_check() -> Option<UpdateHandle> {
    let opt_out = std::env::var(OPT_OUT_ENV).ok();
    if !should_check_in_background(
        cfg!(debug_assertions),
        std::io::stderr().is_terminal(),
        opt_out.as_deref(),
    ) {
        return None;
    }

    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let result = check_with_interval(DAILY_INTERVAL).ok().flatten();
        let _ = tx.send(result);
    });
    Some(UpdateHandle { rx })
}

/// Print the local version and perform a live GitHub release check.
pub fn print_version_and_check() {
    println!("q {FULL_VERSION}");

    let opt_out = std::env::var(OPT_OUT_ENV).ok();
    if is_opt_out(opt_out.as_deref()) {
        return;
    }

    match check_with_interval(Duration::ZERO) {
        Ok(Some(latest)) => println!("{}", format_update_notice(CURRENT_VERSION, &latest)),
        Ok(None) => println!("q is up to date."),
        Err(err) => eprintln!("Could not check for updates: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_check_in_background_guards() {
        assert!(!should_check_in_background(true, true, None));
        assert!(!should_check_in_background(false, false, None));
        assert!(!should_check_in_background(false, true, Some("1")));
        assert!(!should_check_in_background(false, true, Some("true")));
        assert!(!should_check_in_background(false, true, Some("yes")));

        assert!(should_check_in_background(false, true, None));
        assert!(should_check_in_background(false, true, Some("")));
        assert!(should_check_in_background(false, true, Some("0")));
        assert!(should_check_in_background(false, true, Some("false")));
        assert!(should_check_in_background(false, true, Some("FALSE")));
    }

    #[test]
    fn test_format_update_notice_normalizes_v_prefix() {
        let notice = format_update_notice("0.1.0", "v0.2.0");
        assert_eq!(
            notice,
            "A new version of q is available: v0.1.0 -> v0.2.0 (https://github.com/NiltonVolpato/q/releases/latest)"
        );

        let notice_no_v = format_update_notice("v0.2.0", "0.3.0");
        assert_eq!(
            notice_no_v,
            "A new version of q is available: v0.2.0 -> v0.3.0 (https://github.com/NiltonVolpato/q/releases/latest)"
        );
    }

    #[test]
    fn test_update_handle_try_take_notice_non_blocking_states() {
        let (tx, rx) = mpsc::sync_channel(1);
        let handle = UpdateHandle { rx };

        // Pending channel returns None immediately without blocking.
        assert_eq!(handle.try_take_notice(), None);

        // Sending a version produces a formatted notice.
        tx.send(Some("v9.9.9".to_owned())).unwrap();
        let notice = handle.try_take_notice().expect("should receive notice");
        assert!(notice.contains("v9.9.9"));
        assert!(notice.contains(RELEASES_URL));

        // Channel reporting no update returns None.
        let (tx_none, rx_none) = mpsc::sync_channel(1);
        let handle_none = UpdateHandle { rx: rx_none };
        tx_none.send(None).unwrap();
        assert_eq!(handle_none.try_take_notice(), None);

        // Dropped sender returns None without panicking.
        let (tx_drop, rx_drop) = mpsc::sync_channel::<Option<String>>(1);
        drop(tx_drop);
        let handle_drop = UpdateHandle { rx: rx_drop };
        assert_eq!(handle_drop.try_take_notice(), None);
    }

    #[test]
    fn test_fake_informer_detects_newer_version() {
        let informer = update_informer::fake(registry::GitHub, REPO, "0.1.0", "0.2.0")
            .interval(Duration::ZERO)
            .timeout(Duration::ZERO);
        let version = informer
            .check_version()
            .expect("fake check succeeds")
            .expect("newer version reported");
        assert_eq!(version.to_string(), "v0.2.0");
    }

    #[test]
    fn test_full_version_matches_pkg_version_in_debug() {
        assert!(FULL_VERSION.starts_with(CURRENT_VERSION));
        if cfg!(debug_assertions) {
            assert_eq!(FULL_VERSION, CURRENT_VERSION);
        }
    }
}
