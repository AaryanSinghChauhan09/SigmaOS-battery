// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-battery CLI

use sigmaos_battery::BatteryInfo;
use std::env;
use std::process::exit;

fn usage() -> ! {
    eprintln!("sigmaos-battery — SigmaOS battery and power management tool");
    eprintln!();
    eprintln!("Usage:");
    eprintln!("  sigmaos-battery          Show battery status");
    eprintln!("  sigmaos-battery --json   Show battery status in JSON format");
    exit(2);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let info = BatteryInfo::from_sysfs();

    match args.first().map(|s| s.as_str()) {
        Some("--json") => {
            println!("{}", serde_json::to_string_pretty(&info).unwrap());
        }
        Some("-h") | Some("--help") | None => {
            println!("{}", info.status_line());
        }
        _ => usage(),
    }
}
