use std::fs::{self, File};

use anyhow::Result;
use log::{debug, warn};
use serde::{Deserialize, Serialize};
use strum::FromRepr;

use crate::constants::{ALLIUM_POWER_SETTINGS, BATTERY_WARNING_THRESHOLD};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerSettings {
    pub power_button_action: PowerButtonAction,
    pub lid_close_action: PowerButtonAction,
    pub auto_sleep_when_charging: bool,
    pub auto_sleep_duration_minutes: i32,
    #[serde(default)]
    pub volume_on_startup: VolumeOnStartup,
    /// Battery percentage at or below which the indicator LED lights; 0 disables it.
    #[serde(default = "PowerSettings::default_low_battery_led_percentage")]
    pub low_battery_led_percentage: i32,
    /// Whether the indicator LED flashes while the device is suspended.
    #[serde(default)]
    pub suspend_led: bool,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, FromRepr, Default)]
pub enum PowerButtonAction {
    #[default]
    Suspend,
    Shutdown,
    Nothing,
}

/// What the volume is set to when the device powers on.
#[derive(Debug, Copy, Clone, Serialize, Deserialize, FromRepr, Default)]
pub enum VolumeOnStartup {
    /// Restore the volume the device was turned off at.
    #[default]
    Restore,
    Muted,
}

impl PowerButtonAction {
    pub fn suspend() -> Self {
        PowerButtonAction::Suspend
    }
    pub fn shutdown() -> Self {
        PowerButtonAction::Shutdown
    }
    pub fn nothing() -> Self {
        PowerButtonAction::Nothing
    }
}

impl Default for PowerSettings {
    fn default() -> Self {
        Self {
            lid_close_action: PowerButtonAction::Shutdown,
            power_button_action: PowerButtonAction::Suspend,
            auto_sleep_when_charging: true,
            auto_sleep_duration_minutes: 5,
            volume_on_startup: VolumeOnStartup::Restore,
            low_battery_led_percentage: Self::default_low_battery_led_percentage(),
            suspend_led: false,
        }
    }
}

impl PowerSettings {
    pub fn new() -> Self {
        Default::default()
    }

    fn default_low_battery_led_percentage() -> i32 {
        BATTERY_WARNING_THRESHOLD
    }

    pub fn load() -> Result<Self> {
        if ALLIUM_POWER_SETTINGS.exists() {
            debug!("found state, loading from file");
            let file = File::open(ALLIUM_POWER_SETTINGS.as_path())?;
            if let Ok(json) = serde_json::from_reader(file) {
                return Ok(json);
            }
            warn!("failed to read power file, removing");
            fs::remove_file(ALLIUM_POWER_SETTINGS.as_path())?;
        }
        Ok(Self::new())
    }

    pub fn save(&self) -> Result<()> {
        let file = File::create(ALLIUM_POWER_SETTINGS.as_path())?;
        serde_json::to_writer(file, &self)?;
        Ok(())
    }
}
