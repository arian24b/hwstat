mod battery;
mod cli;
mod config;
mod platform;
mod service;
mod stats;

use anyhow::{anyhow, Result};
use clap::Parser;
use cli::{BatteryCommand, Cli, Commands, ServiceCommand, SyncArgs};

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(command) => execute_command(command),
        None => interactive_loop(),
    }
}

fn interactive_loop() -> Result<()> {
    loop {
        let next = cli::prompt_command()?;
        match next {
            Some(command) => {
                if let Err(err) = execute_command(command) {
                    eprintln!("error: {err}");
                }
                cli::pause();
            }
            None => return Ok(()),
        }
    }
}

fn execute_command(command: Commands) -> Result<()> {
    match command {
        Commands::Info => stats::print_info(),
        Commands::Cpu => stats::print_cpu(),
        Commands::Mem => stats::print_mem(),
        Commands::Disk => stats::print_disk(),
        Commands::Load => stats::print_load(),
        Commands::Temp => stats::print_temp(),
        Commands::Freq => stats::print_freq(),
        Commands::Sync(args) => sync_and_drop_caches(args),
        Commands::Battery { command } => battery_command(command),
        Commands::Service { command } => service_command(command),
    }
}

fn sync_and_drop_caches(args: SyncArgs) -> Result<()> {
    platform::run_sync()?;

    let Some(mode) = args.drop_caches else {
        println!("sync completed");
        return Ok(());
    };

    if !cfg!(target_os = "linux") {
        return Err(anyhow!("drop-caches is only supported on Linux"));
    }

    if !args.force {
        return Err(anyhow!("drop-caches requires --force and root privileges"));
    }

    if !platform::is_root() {
        return Err(anyhow!("drop-caches requires root privileges"));
    }

    let mode = platform::parse_drop_caches_mode(&mode)?;
    platform::drop_caches(mode)?;
    println!("sync and drop-caches completed");
    Ok(())
}

fn battery_command(command: BatteryCommand) -> Result<()> {
    if !cfg!(target_os = "linux") {
        return Err(anyhow!("battery management is only supported on Linux"));
    }

    match command {
        BatteryCommand::Status => {
            let status = battery::BatteryStatus::new()?;
            println!(
                "battery: {}% | charging: {} | ac: {}",
                status.charge_percent, status.is_charging, status.is_ac_connected
            );
            Ok(())
        }
        BatteryCommand::Run { max, min, interval } => {
            let mut config = config::HwstatConfig::load();
            if let Some(max) = max {
                config.battery.max_charge = max;
            }
            if let Some(min) = min {
                config.battery.min_charge = min;
            }
            if let Some(interval) = interval {
                config.battery.interval_secs = interval;
            }

            let manager = battery::ChargeManager::new(config.battery);
            manager.run()
        }
        BatteryCommand::Set { max } => {
            let manager = battery::ChargeManager::new(config::BatteryConfig::default());
            manager.set_charge_threshold(max)
        }
    }
}

fn service_command(command: ServiceCommand) -> Result<()> {
    if !cfg!(target_os = "linux") {
        return Err(anyhow!(
            "systemd service management is only supported on Linux"
        ));
    }

    match command {
        ServiceCommand::Install => service::install_unit(),
        ServiceCommand::Uninstall => service::uninstall_unit(),
        ServiceCommand::Start => service::systemctl("start"),
        ServiceCommand::Stop => service::systemctl("stop"),
        ServiceCommand::Enable => service::systemctl("enable"),
        ServiceCommand::Disable => service::systemctl("disable"),
        ServiceCommand::Status => service::systemctl("status"),
    }
}
