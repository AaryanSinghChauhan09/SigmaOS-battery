// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS-battery — Battery and power management tool.
//!
//! Provides battery status, power information, and energy management.

use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub capacity_percent: u8,
    pub status: String,
    pub energy_wh: f32,
    pub power_w: f32,
}

impl BatteryInfo {
    pub fn from_sysfs() -> Self {
        let capacity =
            Self::read_sysfs_int("/sys/class/power_supply/BAT0/capacity").unwrap_or(0) as u8;
        let status =
            Self::read_sysfs_str("/sys/class/power_supply/BAT0/status").unwrap_or("Unknown".into());
        let energy = Self::read_sysfs_float("/sys/class/power_supply/BAT0/energy_now")
            .unwrap_or(0.0)
            / 1_000_000.0;
        let power = Self::read_sysfs_float("/sys/class/power_supply/BAT0/power_now").unwrap_or(0.0)
            / 1_000_000.0;

        Self {
            capacity_percent: capacity,
            status,
            energy_wh: energy,
            power_w: power,
        }
    }

    fn read_sysfs_int(path: &str) -> Option<u64> {
        fs::read_to_string(path).ok()?.trim().parse().ok()
    }

    fn read_sysfs_float(path: &str) -> Option<f32> {
        fs::read_to_string(path).ok()?.trim().parse().ok()
    }

    fn read_sysfs_str(path: &str) -> Option<String> {
        Some(fs::read_to_string(path).ok()?.trim().to_string())
    }

    pub fn status_line(&self) -> String {
        format!(
            "battery: {}% | {} | {:.2} Wh | {:.2} W",
            self.capacity_percent, self.status, self.energy_wh, self.power_w
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_battery_info() {
        let info = BatteryInfo::from_sysfs();
        assert!(info.capacity_percent <= 100);
    }
}
