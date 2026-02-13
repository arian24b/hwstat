use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwstatConfig {
    pub battery: BatteryConfig,
}

impl HwstatConfig {
    pub fn load() -> Self {
        let default = HwstatConfig {
            battery: BatteryConfig::default(),
        };

        let paths = config_paths();
        for path in paths {
            if let Ok(contents) = fs::read_to_string(&path) {
                if let Ok(cfg) = toml::from_str::<HwstatConfig>(&contents) {
                    return cfg;
                }
            }
        }

        default
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryConfig {
    pub max_charge: u32,
    pub min_charge: u32,
    pub interval_secs: u64,
    pub lock_secs: u64,
}

impl Default for BatteryConfig {
    fn default() -> Self {
        Self {
            max_charge: 80,
            min_charge: 20,
            interval_secs: 60,
            lock_secs: 15 * 60,
        }
    }
}

fn config_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    paths.push(PathBuf::from("/etc/hwstat/config.toml"));

    if let Ok(home) = std::env::var("HOME") {
        let mut path = PathBuf::from(home);
        path.push(".config/hwstat/config.toml");
        paths.push(path);
    }

    paths
}
