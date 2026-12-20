//! Only one daemon may listen at a time: two would type every dictation twice.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// Held for the daemon's lifetime; the OS releases the lock when the process exits.
pub struct InstanceLock(#[allow(dead_code)] File);

/// One lock per user, outside TEMP: Gentle Shell gives every session its own TEMP directory.
pub fn lock_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/state")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("niceterminal-voice").join("listen.lock")
}

pub fn acquire(path: &Path) -> Result<InstanceLock> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let file = File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(InstanceLock(file)),
        Err(TryLockError::WouldBlock) => bail!(
            "another niceterminal-voice is already listening; stop it first (/voz off or close that terminal)"
        ),
        Err(TryLockError::Error(e)) => {
            Err(e).with_context(|| format!("cannot lock {}", path.display()))
        }
    }
}
