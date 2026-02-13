use anyhow::{anyhow, Result};
use std::fs;
use std::process::Command;

#[derive(Clone, Copy, Debug)]
pub enum DropCachesMode {
    One,
    Two,
    Three,
    All,
}

pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }

    #[cfg(not(unix))]
    {
        false
    }
}

pub fn run_sync() -> Result<()> {
    let status = Command::new("sync").status()?;
    if !status.success() {
        return Err(anyhow!("sync failed"));
    }
    Ok(())
}

pub fn parse_drop_caches_mode(value: &str) -> Result<DropCachesMode> {
    match value.trim().to_lowercase().as_str() {
        "1" => Ok(DropCachesMode::One),
        "2" => Ok(DropCachesMode::Two),
        "3" => Ok(DropCachesMode::Three),
        "all" => Ok(DropCachesMode::All),
        _ => Err(anyhow!("drop-caches must be one of: 1, 2, 3, all")),
    }
}

pub fn drop_caches(mode: DropCachesMode) -> Result<()> {
    let sequence = match mode {
        DropCachesMode::One => vec!["1"],
        DropCachesMode::Two => vec!["2"],
        DropCachesMode::Three => vec!["3"],
        DropCachesMode::All => vec!["1", "2", "3"],
    };

    for value in sequence {
        fs::write("/proc/sys/vm/drop_caches", value)?;
    }

    Ok(())
}
