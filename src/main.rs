// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-battery CLI

use sigmaos_battery::BatteryInfo;
use std::env;
use std::process::exit;

const USAGE: &str = "sigmaos-battery — SigmaOS battery and power management tool";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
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
        _ => help(),
    }
}
