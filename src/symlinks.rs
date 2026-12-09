use std::path::{Path, PathBuf};

/// Supported alias binary names that dispatch into `q` modes via `argv[0]`.
pub const ALIASES: &[&str] = &["qe", "qp", "qv", "qq"];

#[derive(Clone, Debug, PartialEq, Eq)]
enum SymlinkState {
    Created,
    AlreadyInstalled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SymlinkResult {
    alias: &'static str,
    path: PathBuf,
    state: SymlinkState,
}

#[cfg(unix)]
fn points_to_target(link_path: &Path, dir: &Path, target_name: &str) -> bool {
    let Ok(existing_target) = std::fs::read_link(link_path) else {
        return false;
    };
    if existing_target == Path::new(target_name) {
        return true;
    }
    let expected = dir.join(target_name);
    match (std::fs::canonicalize(link_path), std::fs::canonicalize(expected)) {
        (Ok(actual_canon), Ok(expected_canon)) => actual_canon == expected_canon,
        _ => false,
    }
}

#[cfg(unix)]
fn install_symlinks_in(dir: &Path, target_name: &str) -> anyhow::Result<Vec<SymlinkResult>> {
    let mut plan: Vec<(&'static str, PathBuf, SymlinkState)> = Vec::with_capacity(ALIASES.len());
    let mut conflicts: Vec<String> = Vec::new();

    for &alias in ALIASES {
        let link_path = dir.join(alias);
        match std::fs::symlink_metadata(&link_path) {
            Ok(meta) => {
                if meta.file_type().is_symlink() && points_to_target(&link_path, dir, target_name) {
                    plan.push((alias, link_path, SymlinkState::AlreadyInstalled));
                } else {
                    conflicts.push(link_path.display().to_string());
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                plan.push((alias, link_path, SymlinkState::Created));
            }
            Err(err) => {
                return Err(anyhow::anyhow!(
                    "failed to inspect {}: {err}",
                    link_path.display()
                ));
            }
        }
    }

    if !conflicts.is_empty() {
        anyhow::bail!(
            "refusing to overwrite existing path(s): {}",
            conflicts.join(", ")
        );
    }

    let mut results = Vec::with_capacity(plan.len());
    for (alias, link_path, state) in plan {
        if state == SymlinkState::Created {
            std::os::unix::fs::symlink(target_name, &link_path).map_err(|err| {
                anyhow::anyhow!("failed to create symlink {}: {err}", link_path.display())
            })?;
        }
        results.push(SymlinkResult {
            alias,
            path: link_path,
            state,
        });
    }

    Ok(results)
}

#[cfg(not(unix))]
fn install_symlinks_in(_dir: &Path, _target_name: &str) -> anyhow::Result<Vec<SymlinkResult>> {
    anyhow::bail!("--install-symlinks is only supported on Unix platforms.")
}

/// Create `qe`, `qp`, `qv`, and `qq` symlinks alongside the running `q` binary.
///
/// # Errors
/// Returns an error if the executable path cannot be determined, if an
/// unrelated file or symlink already exists at any alias path, or if creating
/// a symlink fails.
pub fn install_symlinks() -> anyhow::Result<()> {
    let exe = std::env::current_exe()
        .map_err(|err| anyhow::anyhow!("failed to locate current executable: {err}"))?;
    let dir = exe
        .parent()
        .ok_or_else(|| anyhow::anyhow!("executable has no parent directory: {}", exe.display()))?;
    let target_name = exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("q");

    let results = install_symlinks_in(dir, target_name)?;
    for entry in results {
        match entry.state {
            SymlinkState::Created => {
                println!(
                    "created {} -> {} ({})",
                    entry.alias,
                    target_name,
                    entry.path.display()
                );
            }
            SymlinkState::AlreadyInstalled => {
                println!(
                    "already exists {} -> {} ({})",
                    entry.alias,
                    target_name,
                    entry.path.display()
                );
            }
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs as unix_fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_test_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("kew_symlinks_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("q"), b"binary").unwrap();
        dir
    }

    #[test]
    fn test_install_symlinks_creates_and_is_idempotent() {
        let dir = temp_test_dir("happy");

        let first = install_symlinks_in(&dir, "q").unwrap();
        assert_eq!(first.len(), ALIASES.len());
        assert!(first.iter().all(|r| r.state == SymlinkState::Created));

        for &alias in ALIASES {
            let target = fs::read_link(dir.join(alias)).unwrap();
            assert_eq!(target, Path::new("q"));
        }

        let second = install_symlinks_in(&dir, "q").unwrap();
        assert_eq!(second.len(), ALIASES.len());
        assert!(
            second
                .iter()
                .all(|r| r.state == SymlinkState::AlreadyInstalled)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_install_symlinks_refuses_to_overwrite_existing_file() {
        let dir = temp_test_dir("conflict_file");
        let existing = dir.join("qe");
        fs::write(&existing, b"keep me").unwrap();

        let err = install_symlinks_in(&dir, "q").unwrap_err();
        assert!(err.to_string().contains("refusing to overwrite"));
        assert!(err.to_string().contains("qe"));
        assert_eq!(fs::read(&existing).unwrap(), b"keep me");
        assert!(!dir.join("qp").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_install_symlinks_refuses_to_overwrite_unrelated_symlink() {
        let dir = temp_test_dir("conflict_symlink");
        let existing = dir.join("qq");
        unix_fs::symlink("other-tool", &existing).unwrap();

        let err = install_symlinks_in(&dir, "q").unwrap_err();
        assert!(err.to_string().contains("refusing to overwrite"));
        assert!(err.to_string().contains("qq"));
        assert_eq!(fs::read_link(&existing).unwrap(), Path::new("other-tool"));

        let _ = fs::remove_dir_all(&dir);
    }
}
