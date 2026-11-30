//! Persists desktop settings; imports no sibling modules.
//! The capture shortcut persisted in the app config directory. Launch at
//! login is persisted by the operating system through the autostart plugin.
//!
//! Lives in `settings.json` under the app's config directory
//! (`~/Library/Application Support/works.constellation.nebula` on macOS).
//! Written with its defaults on first launch, and always through nebula-core's
//! durable write helper: replaced whole, flushed with its directory, and
//! owner-only, exactly as the CLI writes the corpus.

#![expect(
    clippy::disallowed_methods,
    reason = "the settings adapter checks for an existing entry and restricts its app configuration directory"
)]

use crate::fail_open;
use fs4::{FileExt, TryLockError};
use nebula_core::fs::{
    create_private_dir_all, open_private_lock, read_regular_text, validate_private_lock,
    write_private_atomic,
};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The shortcut registered when the settings file names none.
pub(crate) const DEFAULT_CAPTURE_SHORTCUT: &str = "Alt+Space";

/// Filename under the app config directory.
pub(crate) const FILE_NAME: &str = "settings.json";

/// Why the settings file could not be written.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// nebula-core's filesystem helper failed; its error
    /// already names the action and the path.
    #[error(transparent)]
    Write(#[from] nebula_core::Error),

    /// A filesystem call on the lock file or directory failed.
    #[error("could not {action} {}: {source}", .path.display())]
    Io {
        /// What was attempted.
        action: &'static str,
        /// The path it was attempted on.
        path: PathBuf,
        /// The operating system's reason.
        source: std::io::Error,
    },

    /// The settings would not serialize.
    #[error("could not serialize settings: {0}")]
    Serialize(#[source] serde_json::Error),

    /// Another app instance held the settings lock for the whole wait.
    #[error("settings busy ({}; holder: {holder})", .lock.display())]
    Busy {
        /// The lock file.
        lock: PathBuf,
        /// What the holder recorded in it.
        holder: String,
    },
}

/// A failed filesystem call on `path`.
fn io(action: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> SettingsError {
    let path = path.to_path_buf();
    move |source| SettingsError::Io {
        action,
        path,
        source,
    }
}

/// Everything the user can change without a rebuild.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    /// The global shortcut that toggles the capture window, in the
    /// `tauri-plugin-global-shortcut` syntax, e.g. `Alt+Space` or
    /// `CmdOrCtrl+Shift+N`.
    pub capture_shortcut: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            capture_shortcut: DEFAULT_CAPTURE_SHORTCUT.to_string(),
        }
    }
}

/// Read `settings.json` from `dir`, writing the defaults there when it is
/// missing. A file that will not parse falls back to the defaults rather than
/// taking the shortcut away; the error is returned alongside so the caller
/// can show it in the tray and main window.
pub(crate) fn load(dir: &Path) -> (Settings, Option<String>) {
    let path = dir.join(FILE_NAME);
    let raw = match read_regular_text(&path) {
        Ok(Some(raw)) => raw,
        Ok(None) => {
            return write_defaults(dir, &path);
        }
        Err(e) => {
            return (
                Settings::default(),
                Some(format!(
                    "could not read {}: {e}; using default capture shortcut `{}`",
                    path.display(),
                    DEFAULT_CAPTURE_SHORTCUT
                )),
            );
        }
    };
    match serde_json::from_str(&raw) {
        Ok(s) => (s, None),
        Err(e) => (
            Settings::default(),
            Some(format!(
                "invalid {}: {e}; using default capture shortcut `{}`",
                path.display(),
                DEFAULT_CAPTURE_SHORTCUT
            )),
        ),
    }
}

fn write_defaults(dir: &Path, path: &Path) -> (Settings, Option<String>) {
    let s = Settings::default();
    let written = with_lock(dir, || match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            write_file(dir, &s)?;
            Ok(true)
        }
        Err(e) => Err(io("inspect", path)(e)),
    });
    if matches!(written, Ok(false)) {
        return load(dir);
    }
    let warn = written
        .err()
        .map(|e| format!("could not write {}: {e}", path.display()));
    (s, warn)
}

/// Replace the settings file atomically so a crash cannot leave partial JSON.
pub(crate) fn save(dir: &Path, settings: &Settings) -> Result<(), SettingsError> {
    with_lock(dir, || write_file(dir, settings))
}

fn write_file(dir: &Path, settings: &Settings) -> Result<(), SettingsError> {
    create_private_dir_all(dir)?;
    let mut json = serde_json::to_vec_pretty(settings).map_err(SettingsError::Serialize)?;
    json.push(b'\n');
    Ok(write_private_atomic(&dir.join(FILE_NAME), json)?)
}

/// A process-level lock keeps separate app instances from writing settings at
/// once. Its persistent holder text makes a bounded wait actionable.
fn with_lock<T>(
    dir: &Path,
    f: impl FnOnce() -> Result<T, SettingsError>,
) -> Result<T, SettingsError> {
    create_private_dir_all(dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .map_err(io("restrict", dir))?;
    let lock_path = dir.join("settings.lock");
    let mut file = open_private_lock(&lock_path)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match FileExt::try_lock(&file) {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(TryLockError::WouldBlock) => {
                let mut holder = String::new();
                // Fail open: the holder's name only improves the message; the
                // refusal is `Busy` whether or not it can be read.
                fail_open(
                    "reading who holds the settings lock",
                    file.seek(SeekFrom::Start(0))
                        .and_then(|_| file.read_to_string(&mut holder)),
                );
                return Err(SettingsError::Busy {
                    lock: lock_path,
                    holder: holder.trim().to_string(),
                });
            }
            Err(TryLockError::Error(e)) => return Err(io("lock", &lock_path)(e)),
        }
    }
    // Recheck the descriptor after waiting, before mutating holder bytes.
    validate_private_lock(&file, &lock_path)?;
    file.set_len(0)
        .and_then(|()| file.seek(SeekFrom::Start(0)).map(drop))
        .map_err(io("reset", &lock_path))?;
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |value| value.as_secs());
    write!(
        file,
        "pid={} at={} label=nebula-settings",
        std::process::id(),
        since_epoch
    )
    .and_then(|()| file.sync_all())
    .map_err(io("write", &lock_path))?;
    // Closing the handle releases the advisory lock on every return path.
    f()
}
