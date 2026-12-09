// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS-battery — Battery and power management tool.
//!
//! Scans `/sys/class/power_supply/` for batteries and AC adapters.
//! Handles both `energy_*` (µWh) and `charge_*` (µAh, converted via
//! `voltage_now`) units, multi-battery systems, and discharge-time
//! estimates.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const SYSFS_ROOT: &str = "/sys/class/power_supply";

/// Kernel-reported supply type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupplyType {
    Battery,
    Mains,
    Ups,
    Usb,
    Unknown,
}

impl SupplyType {
    fn parse(s: &str) -> Self {
        match s.trim() {
            "Battery" => SupplyType::Battery,
            "Mains" => SupplyType::Mains,
            "UPS" => SupplyType::Ups,
            "USB" | "USB_ACA" | "USB_CDP" | "USB_DCP" | "USB_PD" | "USB_PD_DRP"
            | "Apple_Brick_ID" | "BrickID" => SupplyType::Mains,
            _ => SupplyType::Unknown,
        }
    }
}

/// Normalized battery state (kernel `status` strings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryState {
    Charging,
    Discharging,
    Full,
    NotCharging,
    Unknown,
}

impl BatteryState {
    fn parse(s: &str) -> Self {
        match s.trim() {
            "Charging" => BatteryState::Charging,
            "Discharging" => BatteryState::Discharging,
            "Full" => BatteryState::Full,
            "Not charging" | "Unknown" => BatteryState::NotCharging,
            _ => BatteryState::Unknown,
        }
    }
}

/// One power_supply device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Supply {
    /// Directory name, e.g. `BAT0`, `ADP1`, `hidpp_battery_0`.
    pub name: String,
    pub kind: SupplyType,
    /// `capacity` 0–100 when the kernel exposes it.
    pub capacity_percent: Option<u8>,
    /// Raw kernel status string.
    pub status_raw: String,
    /// Current energy in µWh (energy_* direct, or charge_* × voltage).
    pub energy_now_uw: Option<u64>,
    /// Full/design energy in µWh.
    pub energy_full_uw: Option<u64>,
    /// Current power draw in µW (negative while charging on some drivers).
    pub power_now_uw: Option<i64>,
    /// Voltage in µV.
    pub voltage_now_uv: Option<u64>,
}

impl Supply {
    /// Parse a power_supply sysfs directory.
    pub fn from_dir(dir: &Path) -> Option<Self> {
        let name = dir.file_name()?.to_string_lossy().to_string();
        let kind = SupplyType::parse(&read_str(&dir.join("type"))?);
        let status_raw = read_str(&dir.join("status")).unwrap_or_else(|| "Unknown".into());
        let capacity_percent = read_u64(&dir.join("capacity"))
            .and_then(|v| u8::try_from(v).ok())
            .filter(|&v| v <= 100);
        let voltage_now_uv = read_u64(&dir.join("voltage_now"));

        // energy_* are µWh directly; charge_* are µAh → µWh via voltage.
        let energy_now_uw = read_u64(&dir.join("energy_now")).or_else(|| {
            let ch = read_u64(&dir.join("charge_now"))?;
            let v = read_u64(&dir.join("voltage_now"))?;
            ch.checked_mul(v).map(|x| x / 1_000_000)
        });
        let energy_full_uw = read_u64(&dir.join("energy_full")).or_else(|| {
            let ch = read_u64(&dir.join("charge_full"))?;
            let v = read_u64(&dir.join("voltage_now"))?;
            ch.checked_mul(v).map(|x| x / 1_000_000)
        });
        let power_now_uw = read_i64(&dir.join("power_now")).or_else(|| {
            let ci = read_i64(&dir.join("current_now"))?;
            let v = read_u64(&dir.join("voltage_now"))?;
            Some(ci * v as i64 / 1_000_000)
        });

        Some(Supply {
            name,
            kind,
            capacity_percent,
            status_raw,
            energy_now_uw,
            energy_full_uw,
            power_now_uw,
            voltage_now_uv,
        })
    }

    pub fn state(&self) -> BatteryState {
        BatteryState::parse(&self.status_raw)
    }

    /// Energy now in Wh.
    pub fn energy_wh(&self) -> f32 {
        self.energy_now_uw.unwrap_or(0) as f32 / 1e6
    }

    /// Power in W (absolute value).
    pub fn power_w(&self) -> f32 {
        self.power_now_uw.unwrap_or(0).unsigned_abs() as f32 / 1e6
    }

    /// Estimated seconds until empty while discharging.
    pub fn time_to_empty_secs(&self) -> Option<u64> {
        if self.state() != BatteryState::Discharging {
            return None;
        }
        let e = self.energy_now_uw?;
        let p = self.power_now_uw?.unsigned_abs();
        // µWh / µW = hours → seconds
        (p > 0).then(|| e * 3600 / p)
    }
}

fn read_str(p: &Path) -> Option<String> {
    Some(fs::read_to_string(p).ok()?.trim().to_string())
}
fn read_u64(p: &Path) -> Option<u64> {
    read_str(p)?.parse().ok()
}
fn read_i64(p: &Path) -> Option<i64> {
    read_str(p)?.parse().ok()
}

/// Scan a power_supply root (defaults to sysfs).
pub fn scan(root: &Path) -> Vec<Supply> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for e in rd.flatten() {
            if let Some(s) = Supply::from_dir(&e.path()) {
                out.push(s);
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// All batteries in the live sysfs tree.
pub fn batteries() -> Vec<Supply> {
    scan(Path::new(SYSFS_ROOT))
        .into_iter()
        .filter(|s| s.kind == SupplyType::Battery)
        .collect()
}

/// AC mains adapters present.
pub fn ac_adapters() -> Vec<Supply> {
    scan(Path::new(SYSFS_ROOT))
        .into_iter()
        .filter(|s| s.kind == SupplyType::Mains)
        .collect()
}

/// Aggregate view across all batteries (laptops with BAT0+BAT1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryInfo {
    /// Capacity of the first battery (or summed approximation).
    pub capacity_percent: u8,
    pub status: String,
    pub energy_wh: f32,
    pub power_w: f32,
    /// Number of battery supplies found.
    pub count: usize,
    /// Estimated seconds until all batteries empty (discharging only).
    pub time_to_empty_secs: Option<u64>,
}

impl BatteryInfo {
    pub fn from_sysfs() -> Self {
        Self::from_supplies(&batteries())
    }

    pub fn from_supplies(sups: &[Supply]) -> Self {
        if sups.is_empty() {
            return Self {
                capacity_percent: 0,
                status: "No battery".into(),
                energy_wh: 0.0,
                power_w: 0.0,
                count: 0,
                time_to_empty_secs: None,
            };
        }
        let energy_wh: f32 = sups.iter().map(Supply::energy_wh).sum();
        let power_w: f32 = sups.iter().map(Supply::power_w).sum();
        // capacity: energy-weighted when possible, else first battery's
        let capacity_percent = if let (Some(now), Some(full)) = (
            sups.iter()
                .filter_map(|s| s.energy_now_uw)
                .reduce(|a, b| a + b),
            sups.iter()
                .filter_map(|s| s.energy_full_uw)
                .reduce(|a, b| a + b),
        ) {
            if full > 0 {
                ((now as f64 / full as f64) * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u8
            } else {
                sups[0].capacity_percent.unwrap_or(0)
            }
        } else {
            sups[0].capacity_percent.unwrap_or(0)
        };
        let status = sups[0].status_raw.clone();
        let tte = if sups.iter().all(|s| s.state() == BatteryState::Discharging) {
            let e: u64 = sups.iter().filter_map(|s| s.energy_now_uw).sum();
            let p: u64 = sups
                .iter()
                .filter_map(|s| s.power_now_uw.map(|v| v.unsigned_abs()))
                .sum();
            // µWh / µW = hours → seconds
            (p > 0).then_some(e * 3600 / p)
        } else {
            None
        };
        Self {
            capacity_percent,
            status,
            energy_wh,
            power_w,
            count: sups.len(),
            time_to_empty_secs: tte,
        }
    }

    pub fn status_line(&self) -> String {
        let mut s = format!(
            "battery: {}% | {} | {:.2} Wh | {:.2} W",
            self.capacity_percent, self.status, self.energy_wh, self.power_w
        );
        if let Some(t) = self.time_to_empty_secs {
            s.push_str(&format!(" | ~{} min", t / 60));
        }
        if self.count > 1 {
            s.push_str(&format!(" ({})", self.count));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn mk_supply(dir: &Path, files: &[(&str, &str)]) {
        fs::create_dir_all(dir).unwrap();
        for (name, val) in files {
            let mut f = fs::File::create(dir.join(name)).unwrap();
            writeln!(f, "{val}").unwrap();
        }
    }

    #[test]
    fn parses_energy_units() {
        let root = std::env::temp_dir().join(format!("psu-e-{}", std::process::id()));
        let bat = root.join("BAT0");
        mk_supply(
            &bat,
            &[
                ("type", "Battery"),
                ("status", "Discharging"),
                ("capacity", "87"),
                ("energy_now", "45000000"),
                ("energy_full", "50000000"),
                ("power_now", "15000000"),
                ("voltage_now", "12000000"),
            ],
        );
        let s = Supply::from_dir(&bat).unwrap();
        assert_eq!(s.kind, SupplyType::Battery);
        assert_eq!(s.capacity_percent, Some(87));
        assert_eq!(s.energy_wh(), 45.0);
        assert_eq!(s.power_w(), 15.0);
        // 45Wh / 15W = 3h = 10800s
        assert_eq!(s.time_to_empty_secs(), Some(10800));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn charge_units_convert_via_voltage() {
        let root = std::env::temp_dir().join(format!("psu-c-{}", std::process::id()));
        let bat = root.join("BAT0");
        mk_supply(
            &bat,
            &[
                ("type", "Battery"),
                ("status", "Charging"),
                ("charge_now", "3000000"),   // 3 Ah
                ("charge_full", "4000000"),  // 4 Ah
                ("current_now", "-500000"),  // -0.5 A
                ("voltage_now", "12000000"), // 12 V
            ],
        );
        let s = Supply::from_dir(&bat).unwrap();
        // 3Ah × 12V = 36 Wh = 36_000_000 µWh
        assert_eq!(s.energy_now_uw, Some(36_000_000));
        assert_eq!(s.energy_full_uw, Some(48_000_000));
        // -0.5A × 12V = -6W → abs 6W
        assert_eq!(s.power_w(), 6.0);
        // charging → no tte
        assert_eq!(s.time_to_empty_secs(), None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_finds_all_types() {
        let root = std::env::temp_dir().join(format!("psu-s-{}", std::process::id()));
        mk_supply(
            &root.join("BAT0"),
            &[("type", "Battery"), ("status", "Full")],
        );
        mk_supply(&root.join("ADP1"), &[("type", "Mains")]);
        mk_supply(
            &root.join("hidpp_battery_0"),
            &[("type", "Battery"), ("status", "Discharging")],
        );
        let all = scan(&root);
        assert_eq!(all.len(), 3);
        let bats: Vec<_> = all
            .iter()
            .filter(|s| s.kind == SupplyType::Battery)
            .collect();
        assert_eq!(bats.len(), 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn aggregate_two_batteries() {
        let mk = |name: &str, e: u64, p: i64| Supply {
            name: name.into(),
            kind: SupplyType::Battery,
            capacity_percent: None,
            status_raw: "Discharging".into(),
            energy_now_uw: Some(e),
            energy_full_uw: Some(e * 2),
            power_now_uw: Some(p),
            voltage_now_uv: None,
        };
        let sups = vec![
            mk("BAT0", 30_000_000, 10_000_000),
            mk("BAT1", 20_000_000, 10_000_000),
        ];
        let info = BatteryInfo::from_supplies(&sups);
        assert_eq!(info.count, 2);
        assert_eq!(info.energy_wh, 50.0);
        assert_eq!(info.power_w, 20.0);
        // energy-weighted capacity: 50Wh/100Wh = 50%
        assert_eq!(info.capacity_percent, 50);
        // 50Wh / 20W = 2.5h = 9000s
        assert_eq!(info.time_to_empty_secs, Some(9000));
        assert!(info.status_line().contains("2 batteries") || info.status_line().contains("(2)"));
    }

    #[test]
    fn empty_system() {
        let info = BatteryInfo::from_supplies(&[]);
        assert_eq!(info.count, 0);
        assert_eq!(info.status, "No battery");
    }
}
