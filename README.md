# SigmaOS-battery

SigmaOS battery and power management tool.

## Overview
Provides battery status, power information, and energy management for portable systems.

## Features
- Battery capacity percentage
- Charging status
- Energy level in Wh
- Power consumption in W
- JSON output for scripting
- Reads from /sys/class/power_supply

## Usage

```bash
sigmaos-battery          # Show battery status
sigmaos-battery --json   # Show battery status in JSON format
```

## Build & Test

```sh
cargo build
cargo test
```

## See Also

- [SigmaOS-thermal-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-thermal-manager) — Thermal management
- [SigmaOS-powertop](https://github.com/AaryanSinghChauhan09/SigmaOS-powertop) — Power optimization
- [SigmaOS-uptime](https://github.com/AaryanSinghChauhan09/SigmaOS-uptime) — System uptime
