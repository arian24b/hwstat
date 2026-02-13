# hwstat

Lightweight system stats and battery manager in a single binary.

## Features
- CLI commands for CPU, memory, disk, load, temperature, and frequency
- Linux battery management with optional systemd service
- Minimal dependencies and fast startup

## Install

### Debian/Ubuntu/Raspbian (.deb)
Download the latest `.deb` from GitHub Releases and install:

```bash
sudo dpkg -i hwstat_<version>_<arch>.deb
```

### macOS
Download `hwstat-macos-*.tar.gz` from GitHub Releases and extract:

```bash
tar -xzf hwstat-macos-x64.tar.gz
./hwstat --help
```

## Usage

Interactive mode (no args):

```bash
hwstat
```

Commands:

```bash
hwstat info
hwstat cpu
hwstat mem
hwstat disk
hwstat load
hwstat temp
hwstat freq
hwstat sync
hwstat sync --drop-caches all --force
hwstat battery status
hwstat battery run
hwstat service install
```

## Battery service (Linux)

Install and enable the systemd service:

```bash
sudo hwstat service install
sudo systemctl enable hwstat-battery.service
sudo systemctl start hwstat-battery.service
```

## Configuration

Create `/etc/hwstat/config.toml`:

```toml
[battery]
max_charge = 80
min_charge = 20
interval_secs = 60
lock_secs = 900
```

## Notes
- Battery management and drop-caches are Linux-only features.
- GPU frequency is best-effort and depends on your driver.
