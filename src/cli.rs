use anyhow::{anyhow, Result};
use clap::{Args, Parser, Subcommand};
use std::io::{self, Write};

#[derive(Parser)]
#[command(
    name = "hwstat",
    version,
    about = "Lightweight system stats and battery manager"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Clone, Debug)]
pub enum Commands {
    Info,
    Cpu,
    Mem,
    Disk,
    Load,
    Temp,
    Freq,
    Sync(SyncArgs),
    Battery {
        #[command(subcommand)]
        command: BatteryCommand,
    },
    Service {
        #[command(subcommand)]
        command: ServiceCommand,
    },
}

#[derive(Args, Clone, Debug)]
pub struct SyncArgs {
    #[arg(long, value_name = "1|2|3|all")]
    pub drop_caches: Option<String>,
    #[arg(long)]
    pub force: bool,
}

#[derive(Subcommand, Clone, Debug)]
pub enum BatteryCommand {
    Status,
    Run {
        #[arg(long)]
        max: Option<u32>,
        #[arg(long)]
        min: Option<u32>,
        #[arg(long, value_name = "seconds")]
        interval: Option<u64>,
    },
    Set {
        #[arg(long)]
        max: u32,
    },
}

#[derive(Subcommand, Clone, Debug)]
pub enum ServiceCommand {
    Install,
    Uninstall,
    Start,
    Stop,
    Enable,
    Disable,
    Status,
}

pub fn prompt_command() -> Result<Option<Commands>> {
    clear_screen();
    print_banner();
    println!();
    print_menu();

    print!("choose> ");
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let choice = input.trim().to_lowercase();

    let command = match choice.as_str() {
        "1" | "i" | "info" => Commands::Info,
        "2" | "c" | "cpu" => Commands::Cpu,
        "3" | "m" | "mem" | "memory" => Commands::Mem,
        "4" | "d" | "disk" => Commands::Disk,
        "5" | "l" | "load" => Commands::Load,
        "6" | "t" | "temp" | "temperature" => Commands::Temp,
        "7" | "f" | "freq" | "frequency" => Commands::Freq,
        "8" | "b" | "battery" => Commands::Battery {
            command: BatteryCommand::Status,
        },
        "9" | "brun" | "battery-run" | "battery run" => Commands::Battery {
            command: BatteryCommand::Run {
                max: None,
                min: None,
                interval: None,
            },
        },
        "10" | "sync" => {
            let force = confirm("run drop-caches (requires root)? [y/N]")?;
            Commands::Sync(SyncArgs {
                drop_caches: Some("all".to_string()),
                force,
            })
        }
        "11" | "service" | "install" => Commands::Service {
            command: ServiceCommand::Install,
        },
        "12" | "q" | "quit" | "exit" => return Ok(None),
        _ => return Err(anyhow!("invalid selection")),
    };

    Ok(Some(command))
}

fn clear_screen() {
    print!("\x1b[2J\x1b[H");
    let _ = io::stdout().flush();
}

fn print_banner() {
    let version = env!("CARGO_PKG_VERSION");
    println!("========================================");
    println!("             HWSTAT v{version}");
    println!("     system stats + battery manager");
    println!("========================================");
}

fn print_menu() {
    println!("menu (type number or keyword):");
    println!("  1) info summary        (info)");
    println!("  2) cpu usage           (cpu)");
    println!("  3) memory usage        (mem)");
    println!("  4) disk usage          (disk)");
    println!("  5) load average        (load)");
    println!("  6) temperature         (temp)");
    println!("  7) cpu/gpu frequency   (freq)");
    println!("  8) battery status      (battery, linux)");
    println!("  9) battery run         (battery-run, linux)");
    println!(" 10) sync + drop caches  (sync, linux, root)");
    println!(" 11) install service     (service, linux, root)");
    println!(" 12) quit                (q)");
}

pub fn pause() {
    print!("\npress enter to continue...");
    let _ = io::stdout().flush();
    let mut input = String::new();
    let _ = io::stdin().read_line(&mut input);
}

fn confirm(prompt: &str) -> Result<bool> {
    print!("{prompt} ");
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let value = input.trim().to_lowercase();
    Ok(value == "y" || value == "yes")
}
