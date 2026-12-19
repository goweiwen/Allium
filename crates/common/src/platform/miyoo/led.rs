use std::fs::File;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};

/// GPIO driving the red indicator LED.
const LED_GPIO: u32 = 86;

pub fn set_lit(lit: bool) -> Result<()> {
    let pin_dir = format!("/sys/class/gpio/gpio{LED_GPIO}");
    if !Path::new(&pin_dir).exists() {
        File::create("/sys/class/gpio/export")
            .context("failed to open gpio/export")?
            .write_all(LED_GPIO.to_string().as_bytes())
            .context("failed to export LED gpio")?;
    }

    // Off releases the pin to an input, leaving the LED to the charger
    File::create(format!("{pin_dir}/direction"))
        .context("failed to open LED gpio/direction")?
        .write_all(if lit { b"high" } else { b"in" })
        .context("failed to set LED gpio direction")?;
    Ok(())
}
