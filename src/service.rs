use crate::platform;
use anyhow::{anyhow, Result};
use std::fs;
use std::path::Path;
use std::process::Command;

const UNIT_PATH: &str = "/etc/systemd/system/hwstat-battery.service";

pub fn install_unit() -> Result<()> {
    if !platform::is_root() {
        return Err(anyhow!("service installation requires root"));
    }

    let exe = std::env::current_exe()?;
    let unit = format!(
        "[Unit]\nDescription=HWStat Battery Manager\nAfter=multi-user.target\nWants=network.target\n\n[Service]\nType=simple\nExecStart={} battery run\nRestart=always\nRestartSec=10\nUser=root\nEnvironment=RUST_BACKTRACE=1\n\n[Install]\nWantedBy=multi-user.target\n",
        exe.display()
    );

    fs::write(UNIT_PATH, unit)?;
    daemon_reload()?;
    println!("installed {UNIT_PATH}");
    Ok(())
}

pub fn uninstall_unit() -> Result<()> {
    if !platform::is_root() {
        return Err(anyhow!("service removal requires root"));
    }

    if Path::new(UNIT_PATH).exists() {
        fs::remove_file(UNIT_PATH)?;
        daemon_reload()?;
        println!("removed {UNIT_PATH}");
    }
    Ok(())
}

pub fn systemctl(action: &str) -> Result<()> {
    let status = Command::new("systemctl")
        .arg(action)
        .arg("hwstat-battery.service")
        .status()?;

    if !status.success() {
        return Err(anyhow!("systemctl {action} failed"));
    }

    Ok(())
}

fn daemon_reload() -> Result<()> {
    let status = Command::new("systemctl").arg("daemon-reload").status()?;
    if !status.success() {
        return Err(anyhow!("systemctl daemon-reload failed"));
    }
    Ok(())
}
