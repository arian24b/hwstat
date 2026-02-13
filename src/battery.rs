use crate::config::BatteryConfig;
use crate::platform;
use anyhow::{anyhow, Result};
use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};
use std::{path::Path, thread};

#[derive(Debug, Clone)]
pub struct BatteryStatus {
    pub charge_percent: u32,
    pub is_charging: bool,
    pub is_ac_connected: bool,
}

impl BatteryStatus {
    pub fn new() -> Result<Self> {
        Self::from_sysfs().or_else(|_| Self::from_acpi())
    }

    fn from_sysfs() -> Result<Self> {
        let battery_paths = ["BAT0", "BAT1"];
        let mut battery_dir = None;

        for bat in &battery_paths {
            let path = format!("/sys/class/power_supply/{bat}");
            if Path::new(&path).exists() {
                battery_dir = Some(path);
                break;
            }
        }

        let battery_dir = battery_dir.ok_or_else(|| anyhow!("no battery found in sysfs"))?;

        let capacity_path = format!("{battery_dir}/capacity");
        let charge_percent = fs::read_to_string(&capacity_path)?
            .trim()
            .parse::<u32>()
            .unwrap_or(0);

        let status_path = format!("{battery_dir}/status");
        let status = fs::read_to_string(&status_path)?.trim().to_lowercase();
        let is_charging = status.contains("charging") || status.contains("full");

        let ac_paths = [
            "/sys/class/power_supply/AC/online",
            "/sys/class/power_supply/ACAD/online",
            "/sys/class/power_supply/ADP0/online",
            "/sys/class/power_supply/ADP1/online",
        ];

        let mut is_ac_connected = false;
        for path in &ac_paths {
            if let Ok(content) = fs::read_to_string(path) {
                if content.trim() == "1" {
                    is_ac_connected = true;
                    break;
                }
            }
        }

        Ok(BatteryStatus {
            charge_percent,
            is_charging,
            is_ac_connected,
        })
    }

    fn from_acpi() -> Result<Self> {
        let output = Command::new("acpi").arg("-b").output()?;
        if !output.status.success() {
            return Err(anyhow!("acpi command failed"));
        }

        let output_str = String::from_utf8(output.stdout)?;
        let percent = output_str
            .split('%')
            .next()
            .and_then(|s| s.split_whitespace().last())
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);

        let lower = output_str.to_lowercase();
        let is_charging = lower.contains("charging");
        let is_ac_connected = lower.contains("charging") || lower.contains("full");

        Ok(BatteryStatus {
            charge_percent: percent,
            is_charging,
            is_ac_connected,
        })
    }
}

pub struct ChargeManager {
    config: BatteryConfig,
    threshold_supported: bool,
}

impl ChargeManager {
    pub fn new(config: BatteryConfig) -> Self {
        let threshold_supported = Self::check_threshold_support();
        Self {
            config,
            threshold_supported,
        }
    }

    pub fn set_charge_threshold(&self, threshold: u32) -> Result<()> {
        if !platform::is_root() {
            return Err(anyhow!("charge threshold changes require root"));
        }

        let charge_control_paths = [
            "/sys/class/power_supply/BAT0/charge_control_end_threshold",
            "/sys/class/power_supply/BAT1/charge_control_end_threshold",
            "/sys/class/power_supply/BAT0/charge_stop_threshold",
            "/sys/class/power_supply/BAT1/charge_stop_threshold",
        ];

        for path in &charge_control_paths {
            if Path::new(path).exists() {
                fs::write(path, threshold.to_string())?;
                println!("set charge threshold to {threshold}% at {path}");
                return Ok(());
            }
        }

        if Path::new("/sys/devices/platform/smapi").exists() {
            let path = "/sys/devices/platform/smapi/BAT0/charge_stop_threshold";
            if Path::new(path).exists() {
                fs::write(path, threshold.to_string())?;
                println!("set ThinkPad charge threshold to {threshold}%");
                return Ok(());
            }
        }

        if Path::new("/sys/bus/platform/drivers/ideapad_acpi").exists() {
            let path = "/sys/bus/platform/drivers/ideapad_acpi/VPC2004:00/conservation_mode";
            if Path::new(path).exists() {
                let value = if threshold <= 60 { "1" } else { "0" };
                fs::write(path, value)?;
                println!("set Lenovo conservation mode to {value}");
                return Ok(());
            }
        }

        Err(anyhow!(
            "could not set charge threshold; no compatible method found"
        ))
    }

    pub fn run(&self) -> Result<()> {
        let mut last_charge_lock_time: Option<Instant> = None;
        let mut charging_enabled = true;

        println!("battery manager started");
        if self.threshold_supported {
            println!(
                "mode: auto | max: {}% | min: {}% | lock: {}s",
                self.config.max_charge, self.config.min_charge, self.config.lock_secs
            );
        } else {
            println!(
                "mode: manual | max: {}% | min: {}% | lock: {}s",
                self.config.max_charge, self.config.min_charge, self.config.lock_secs
            );
            println!("hardware charge control not supported; notifications only");
        }

        loop {
            match BatteryStatus::new() {
                Ok(status) => {
                    println!(
                        "battery: {}% | charging: {} | ac: {}",
                        status.charge_percent, status.is_charging, status.is_ac_connected
                    );

                    if self.threshold_supported {
                        self.handle_threshold_mode(
                            &status,
                            &mut last_charge_lock_time,
                            &mut charging_enabled,
                        )?;
                    } else {
                        self.handle_notification_mode(
                            &status,
                            &mut last_charge_lock_time,
                            &mut charging_enabled,
                        );
                    }
                }
                Err(err) => {
                    eprintln!("battery read error: {err}");
                    thread::sleep(Duration::from_secs(self.config.interval_secs * 2));
                }
            }

            thread::sleep(Duration::from_secs(self.config.interval_secs));
        }
    }

    fn check_threshold_support() -> bool {
        let charge_control_paths = [
            "/sys/class/power_supply/BAT0/charge_control_end_threshold",
            "/sys/class/power_supply/BAT1/charge_control_end_threshold",
            "/sys/class/power_supply/BAT0/charge_stop_threshold",
            "/sys/class/power_supply/BAT1/charge_stop_threshold",
        ];

        for path in &charge_control_paths {
            if Path::new(path).exists() {
                return true;
            }
        }

        if Path::new("/sys/devices/platform/smapi").exists() {
            return true;
        }

        if Path::new("/sys/bus/platform/drivers/ideapad_acpi").exists() {
            return true;
        }

        false
    }

    fn disable_charging(&self) -> Result<()> {
        self.set_charge_threshold(self.config.max_charge)
    }

    fn enable_charging(&self) -> Result<()> {
        self.set_charge_threshold(100)
    }

    fn handle_threshold_mode(
        &self,
        status: &BatteryStatus,
        last_charge_lock_time: &mut Option<Instant>,
        charging_enabled: &mut bool,
    ) -> Result<()> {
        if status.charge_percent >= self.config.max_charge
            && status.is_ac_connected
            && *charging_enabled
        {
            if status.charge_percent > 90 {
                if let Err(err) = self.disable_charging() {
                    eprintln!("disable charging error: {err}");
                } else {
                    *charging_enabled = false;
                }
            } else {
                if let Err(err) = self.disable_charging() {
                    eprintln!("disable charging error: {err}");
                } else {
                    *charging_enabled = false;
                    *last_charge_lock_time = Some(Instant::now());
                }
            }
        }

        if !*charging_enabled {
            let should_enable = if let Some(lock_time) = *last_charge_lock_time {
                lock_time.elapsed() >= Duration::from_secs(self.config.lock_secs)
                    || status.charge_percent <= self.config.min_charge
            } else {
                status.charge_percent <= self.config.min_charge
            };

            if should_enable && status.is_ac_connected {
                if let Err(err) = self.enable_charging() {
                    eprintln!("enable charging error: {err}");
                } else {
                    *charging_enabled = true;
                    *last_charge_lock_time = None;
                }
            }
        }

        if !*charging_enabled && !status.is_ac_connected {
            *charging_enabled = true;
            *last_charge_lock_time = None;
        }

        Ok(())
    }

    fn handle_notification_mode(
        &self,
        status: &BatteryStatus,
        last_charge_lock_time: &mut Option<Instant>,
        charging_enabled: &mut bool,
    ) {
        if status.charge_percent >= self.config.max_charge
            && status.is_ac_connected
            && *charging_enabled
        {
            if status.charge_percent > 90 {
                println!(
                    "battery at {}% - unplug power adapter",
                    status.charge_percent
                );
                *charging_enabled = false;
            } else if last_charge_lock_time.is_none() {
                *last_charge_lock_time = Some(Instant::now());
                println!(
                    "battery at {}% - unplug in {} seconds",
                    status.charge_percent, self.config.lock_secs
                );
            } else if last_charge_lock_time.unwrap().elapsed()
                >= Duration::from_secs(self.config.lock_secs)
            {
                println!(
                    "battery at {}% - unplug power adapter now",
                    status.charge_percent
                );
                *charging_enabled = false;
            }
        }

        if !*charging_enabled {
            if status.charge_percent <= self.config.min_charge && !status.is_ac_connected {
                println!(
                    "battery at {}% - connect power adapter",
                    status.charge_percent
                );
                *charging_enabled = true;
                *last_charge_lock_time = None;
            } else if status.charge_percent <= self.config.min_charge && status.is_ac_connected {
                *charging_enabled = true;
                *last_charge_lock_time = None;
            }
        }

        if !*charging_enabled && !status.is_ac_connected && last_charge_lock_time.is_some() {
            *charging_enabled = true;
            *last_charge_lock_time = None;
        }
    }
}
