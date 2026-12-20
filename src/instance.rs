//! Only one daemon may listen at a time: two would type every dictation twice.

use std::fs::{File, TryLockError};
use std::path::Path;

use anyhow::{Context, Result, bail};

/// Held for the daemon's lifetime; the OS releases the lock when the process exits.
pub struct InstanceLock(#[allow(dead_code)] File);

pub fn acquire(path: &Path) -> Result<InstanceLock> {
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
