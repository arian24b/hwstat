use anyhow::{anyhow, Result};
use std::thread;
use std::time::Duration;
use sysinfo::{Disks, System};

pub fn print_info() -> Result<()> {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();

    let load = System::load_average();
    let mem_total = sys.total_memory();
    let mem_used = sys.used_memory();
    let mem_free = preferred_free_memory(&sys);

    println!("cpu usage: {:.1}%", current_cpu_usage()?);
    println!(
        "memory: used {} / total {} (free {})",
        format_bytes(mem_used),
        format_bytes(mem_total),
        format_bytes(mem_free)
    );
    println!(
        "load average: {:.2} {:.2} {:.2}",
        load.one, load.five, load.fifteen
    );
    print_disk_summary()?;
    Ok(())
}

pub fn print_cpu() -> Result<()> {
    println!("cpu usage: {:.1}%", current_cpu_usage()?);
    Ok(())
}

pub fn print_mem() -> Result<()> {
    let mut sys = System::new();
    sys.refresh_memory();
    println!("memory total: {}", format_bytes(sys.total_memory()));
    println!("memory used:  {}", format_bytes(sys.used_memory()));
    println!(
        "memory free:  {}",
        format_bytes(preferred_free_memory(&sys))
    );
    Ok(())
}

pub fn print_disk() -> Result<()> {
    print_disk_summary()
}

pub fn print_load() -> Result<()> {
    let load = System::load_average();
    println!(
        "load average: {:.2} {:.2} {:.2}",
        load.one, load.five, load.fifteen
    );
    Ok(())
}

pub fn print_temp() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        linux::print_temps()
    }

    #[cfg(not(target_os = "linux"))]
    {
        println!("temperature: unsupported on this platform");
        Ok(())
    }
}

pub fn print_freq() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        linux::print_freq()
    }

    #[cfg(not(target_os = "linux"))]
    {
        println!("frequency: unsupported on this platform");
        Ok(())
    }
}

fn current_cpu_usage() -> Result<f32> {
    let mut sys = System::new();
    sys.refresh_cpu_all();
    thread::sleep(Duration::from_millis(200));
    sys.refresh_cpu_all();
    Ok(sys.global_cpu_usage())
}

fn print_disk_summary() -> Result<()> {
    let disks = Disks::new_with_refreshed_list();
    if disks.list().is_empty() {
        return Err(anyhow!("no disks found"));
    }

    let (available, total) = match root_disk_stats(&disks) {
        Some(stats) => stats,
        None => {
            let mut total = 0u64;
            let mut available = 0u64;

            for disk in disks.list() {
                total += disk.total_space();
                available += disk.available_space();
            }

            (available, total)
        }
    };

    println!(
        "disk: available {} / total {}",
        format_bytes(available),
        format_bytes(total)
    );
    Ok(())
}

fn preferred_free_memory(sys: &System) -> u64 {
    let available = sys.available_memory();
    if available > 0 {
        available
    } else {
        sys.free_memory()
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let value = bytes as f64;
    if value >= TB {
        format!("{:.2} TiB", value / TB)
    } else if value >= GB {
        format!("{:.2} GiB", value / GB)
    } else if value >= MB {
        format!("{:.2} MiB", value / MB)
    } else {
        format!("{:.2} KiB", value / KB)
    }
}

fn root_disk_stats(disks: &Disks) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::path::Path;
        let root = Path::new("/");
        for disk in disks.list() {
            if disk.mount_point() == root {
                return Some((disk.available_space(), disk.total_space()));
            }
        }
    }

    #[cfg(windows)]
    {
        use std::path::Path;
        let root = Path::new("C:\\");
        for disk in disks.list() {
            if disk.mount_point() == root {
                return Some((disk.available_space(), disk.total_space()));
            }
        }
    }

    None
}

#[cfg(target_os = "linux")]
mod linux {
    use anyhow::{anyhow, Result};
    use std::fs;
    use std::path::Path;

    pub fn print_temps() -> Result<()> {
        let mut entries = Vec::new();

        if let Ok(dir) = fs::read_dir("/sys/class/thermal") {
            for entry in dir.flatten() {
                let path = entry.path();
                let name = match path.file_name().and_then(|v| v.to_str()) {
                    Some(name) if name.starts_with("thermal_zone") => name.to_string(),
                    _ => continue,
                };

                let temp_path = path.join("temp");
                let temp = read_millideg(&temp_path)?;
                let label = fs::read_to_string(path.join("type")).unwrap_or_else(|_| name);
                entries.push((label.trim().to_string(), temp));
            }
        }

        if entries.is_empty() {
            if let Ok(hwmon) = read_hwmon_temps() {
                if !hwmon.is_empty() {
                    for (label, temp) in hwmon {
                        println!("temp: {} {:.1} C", label, temp);
                    }
                    return Ok(());
                }
            }
            return Err(anyhow!("no temperature sensors found"));
        }

        for (label, temp) in entries {
            println!("temp: {} {:.1} C", label, temp);
        }
        Ok(())
    }

    pub fn print_freq() -> Result<()> {
        let cpu_freqs = read_cpu_freqs();
        if cpu_freqs.is_empty() {
            println!("cpu frequency: unavailable");
        } else {
            let avg = cpu_freqs.iter().sum::<u64>() as f64 / cpu_freqs.len() as f64;
            println!("cpu frequency: {:.0} MHz", avg);
        }

        if let Some(freq) = read_gpu_freq()? {
            println!("gpu frequency: {:.0} MHz", freq);
        } else {
            println!("gpu frequency: unavailable");
        }

        Ok(())
    }

    fn read_millideg(path: &Path) -> Result<f64> {
        let raw = fs::read_to_string(path)?;
        let value: f64 = raw.trim().parse()?;
        Ok(value / 1000.0)
    }

    fn read_hwmon_temps() -> Result<Vec<(String, f64)>> {
        let mut results = Vec::new();
        let dir = fs::read_dir("/sys/class/hwmon")?;
        for entry in dir.flatten() {
            let base = entry.path();
            let name =
                fs::read_to_string(base.join("name")).unwrap_or_else(|_| "hwmon".to_string());
            for temp_entry in fs::read_dir(&base)? {
                let temp_entry = temp_entry?;
                let path = temp_entry.path();
                if let Some(fname) = path.file_name().and_then(|v| v.to_str()) {
                    if !fname.starts_with("temp") || !fname.ends_with("_input") {
                        continue;
                    }
                }

                if let Ok(temp) = read_millideg(&path) {
                    results.push((name.trim().to_string(), temp));
                }
            }
        }

        Ok(results)
    }

    fn read_cpu_freqs() -> Vec<u64> {
        let mut freqs = Vec::new();
        let Ok(dir) = fs::read_dir("/sys/devices/system/cpu") else {
            return freqs;
        };

        for entry in dir.flatten() {
            let path = entry.path();
            let name = match path.file_name().and_then(|v| v.to_str()) {
                Some(name) if name.starts_with("cpu") => name,
                _ => continue,
            };

            if name.chars().skip(3).all(|c| c.is_ascii_digit()) {
                let freq_path = path.join("cpufreq/scaling_cur_freq");
                if let Ok(raw) = fs::read_to_string(freq_path) {
                    if let Ok(freq_khz) = raw.trim().parse::<u64>() {
                        freqs.push(freq_khz / 1000);
                    }
                }
            }
        }

        freqs
    }

    fn read_gpu_freq() -> Result<Option<f64>> {
        let intel_paths = [
            "/sys/class/drm/card0/gt_cur_freq_mhz",
            "/sys/class/drm/card1/gt_cur_freq_mhz",
        ];

        for path in intel_paths {
            if let Ok(raw) = fs::read_to_string(path) {
                if let Ok(freq) = raw.trim().parse::<f64>() {
                    return Ok(Some(freq));
                }
            }
        }

        let amd_paths = [
            "/sys/class/drm/card0/device/pp_dpm_sclk",
            "/sys/class/drm/card1/device/pp_dpm_sclk",
        ];

        for path in amd_paths {
            if let Ok(raw) = fs::read_to_string(path) {
                if let Some(freq) = parse_amd_dpm(&raw) {
                    return Ok(Some(freq));
                }
            }
        }

        Ok(None)
    }

    fn parse_amd_dpm(contents: &str) -> Option<f64> {
        for line in contents.lines() {
            if !line.contains('*') {
                continue;
            }
            let mut parts = line.split_whitespace();
            let _idx = parts.next()?;
            let freq = parts.next()?;
            let freq = freq.trim_end_matches("Mhz");
            if let Ok(freq) = freq.parse::<f64>() {
                return Some(freq);
            }
        }
        None
    }
}
