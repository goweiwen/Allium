mod axp;
mod battery;
mod evdev;
mod framebuffer;
mod led;
mod screen;
pub mod usb_audio;
mod volume;

use std::fmt;
use std::fs::File;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::Command;

use anyhow::Result;
use async_trait::async_trait;
use enum_map::EnumMap;
use log::warn;

use crate::battery::Battery;
use crate::display::settings::DisplaySettings;
use crate::platform::BootSource;
use crate::platform::Key;
use crate::platform::KeyEvent;
use crate::platform::Platform;
use crate::platform::miyoo::evdev::EvdevKeys;
use crate::platform::miyoo::framebuffer::FramebufferDisplay;

use self::battery::{Miyoo283Battery, Miyoo354Battery};

pub struct MiyooPlatform {
    model: MiyooDeviceModel,
    keys: EvdevKeys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MiyooDeviceModel {
    Miyoo283,
    Miyoo285,
    Miyoo354,
}

impl fmt::Display for MiyooDeviceModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MiyooDeviceModel::Miyoo283 => write!(f, "Miyoo Mini (MY283)"),
            MiyooDeviceModel::Miyoo285 => write!(f, "Miyoo Mini Flip (MY285)"),
            MiyooDeviceModel::Miyoo354 => write!(f, "Miyoo Mini+ (MY354)"),
        }
    }
}

#[async_trait(?Send)]
impl Platform for MiyooPlatform {
    type Display = FramebufferDisplay;
    type Battery = Box<dyn Battery>;
    type SuspendContext = ();

    fn new() -> Result<MiyooPlatform> {
        let model = detect_model();

        Ok(MiyooPlatform {
            model,
            keys: EvdevKeys::new()?,
        })
    }

    async fn poll(&mut self) -> KeyEvent {
        self.keys.poll().await
    }

    fn held_keys(&self) -> EnumMap<Key, bool> {
        self.keys.held_keys()
    }

    fn display(&mut self) -> Result<FramebufferDisplay> {
        FramebufferDisplay::new()
    }

    fn display_partial(&mut self) -> Result<FramebufferDisplay> {
        FramebufferDisplay::blank()
    }

    fn battery(&self) -> Result<Box<dyn Battery>> {
        Ok(match self.model {
            MiyooDeviceModel::Miyoo283 => Box::new(Miyoo283Battery::new()),
            MiyooDeviceModel::Miyoo285 | MiyooDeviceModel::Miyoo354 => {
                Box::new(Miyoo354Battery::new())
            }
        })
    }

    fn shutdown(&self) -> Result<()> {
        #[cfg(unix)]
        {
            std::process::Command::new("sync").spawn()?.wait()?;
            match self.model {
                MiyooDeviceModel::Miyoo283 => {
                    let _ = std::process::Command::new("reboot").exec();
                }
                MiyooDeviceModel::Miyoo285 | MiyooDeviceModel::Miyoo354 => {
                    let _ = std::process::Command::new("poweroff").exec();
                }
            }
        }
        Ok(())
    }

    fn boot_source(&self) -> BootSource {
        match self.model {
            MiyooDeviceModel::Miyoo283 => BootSource::Unknown,
            MiyooDeviceModel::Miyoo285 | MiyooDeviceModel::Miyoo354 => {
                match axp::powered_on_by_charger() {
                    Ok(true) => BootSource::Charger,
                    Ok(false) => BootSource::PowerButton,
                    Err(e) => {
                        warn!("failed to read boot source: {e:#}");
                        BootSource::Unknown
                    }
                }
            }
        }
    }

    fn suspend(&self) -> Result<Self::SuspendContext> {
        screen::set_backlight(false)?;
        screen::blank(true)?;
        Ok(())
    }

    fn unsuspend(&self, _ctx: Self::SuspendContext) -> Result<()> {
        screen::blank(false)?;
        screen::set_backlight(true)?;
        Ok(())
    }

    fn set_volume(&mut self, volume: i32) -> Result<()> {
        volume::set_volume(volume)
    }

    fn get_brightness(&self) -> Result<u8> {
        screen::get_brightness()
    }

    fn set_brightness(&mut self, brightness: u8) -> Result<()> {
        screen::set_brightness(brightness)
    }

    fn set_display_settings(&mut self, settings: &mut DisplaySettings) -> Result<()> {
        if settings.contrast < 10 {
            settings.contrast = 10;
        }

        let mut file = match File::create("/proc/mi_modules/mi_disp/mi_disp0") {
            Ok(file) => file,
            Err(err) => {
                warn!("failed to open display settings file: {}", err);
                return Ok(());
            }
        };

        if settings.r < 15 && settings.g < 15 && settings.b < 15 {
            settings.r = 15;
            settings.g = 15;
            settings.b = 15;
        }

        file.write_all(
            format!(
                "csc 0 3 {:.0} {:.0} {:.0} {:.0} 0 0\n",
                settings.contrast, settings.hue, settings.luminance, settings.saturation,
            )
            .as_bytes(),
        )?;
        file.write_all(
            format!(
                "colortemp 0 0 0 0 {:.0} {:.0} {:.0}\n",
                settings.b as f32 * 255.0 / 100.0,
                settings.g as f32 * 255.0 / 100.0,
                settings.r as f32 * 255.0 / 100.0,
            )
            .as_bytes(),
        )?;

        Ok(())
    }

    fn device_model() -> String {
        detect_model().to_string()
    }

    fn firmware() -> String {
        detect_firmware()
    }

    fn has_wifi() -> bool {
        match detect_model() {
            MiyooDeviceModel::Miyoo283 => false,
            MiyooDeviceModel::Miyoo285 | MiyooDeviceModel::Miyoo354 => true,
        }
    }

    fn has_lid() -> bool {
        match detect_model() {
            MiyooDeviceModel::Miyoo283 | MiyooDeviceModel::Miyoo354 => false,
            MiyooDeviceModel::Miyoo285 => true,
        }
    }

    fn has_led() -> bool {
        match detect_model() {
            MiyooDeviceModel::Miyoo283 | MiyooDeviceModel::Miyoo354 => false,
            MiyooDeviceModel::Miyoo285 => true,
        }
    }

    fn set_led(lit: bool) -> Result<()> {
        if Self::has_led() {
            led::set_lit(lit)?;
        }
        Ok(())
    }

    fn daemon(&self) {
        log::info!("Starting Miyoo platform daemon for model {}", self.model);
        if self.model == MiyooDeviceModel::Miyoo285 {
            tokio::spawn(async {
                if let Err(e) = usb_audio::usb_audio_task().await {
                    log::error!("USB audio task failed: {}", e);
                }
            });
        }
    }
}

impl Default for MiyooPlatform {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

fn detect_model() -> MiyooDeviceModel {
    if std::path::Path::new("/dev/input/event1").exists() {
        MiyooDeviceModel::Miyoo285
    } else if std::path::Path::new("/customer/app/axp_test").exists() {
        MiyooDeviceModel::Miyoo354
    } else {
        MiyooDeviceModel::Miyoo283
    }
}

fn detect_firmware() -> String {
    let stdout = Command::new("/etc/fw_printenv").output().unwrap().stdout;
    let stdout = std::str::from_utf8(&stdout).unwrap();
    parse_firmware(stdout).to_string()
}

fn parse_firmware(data: &str) -> &str {
    for line in data.lines() {
        if let Some(version) = line.strip_prefix("miyoo_version=") {
            return version;
        }
    }
    ""
}

pub async fn try_fix_resolution() -> Result<()> {
    if let Some((width, height)) = try_detect_resolution() {
        tokio::process::Command::new("fbset")
            .arg("-g")
            .arg(width.to_string())
            .arg(height.to_string())
            .arg(width.to_string())
            .arg((height * 3).to_string())
            .arg("32") // bpp
            .spawn()?
            .wait()
            .await?;
    }
    Ok(())
}

fn try_detect_resolution() -> Option<(u32, u32)> {
    let content = std::fs::read_to_string("/proc/mi_modules/fb/mi_fb0").ok()?;
    let line = content
        .lines()
        .find(|l| l.contains("Current TimingWidth="))?;

    let start = line.find("Current TimingWidth=")?;
    let rest = &line[start + "Current TimingWidth=".len()..];
    let (width, rest) = rest.split_once(',')?;
    let width: u32 = width.parse().ok()?;

    let height_start = rest.find("TimingWidth=")?;
    let rest = &rest[height_start + "TimingWidth=".len()..];
    let (height, _) = rest.split_once(',')?;
    let height: u32 = height.parse().ok()?;

    Some((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_firmware() {
        let data = r#"SdUpgradeImage=miyoo354_fw.img
baudrate=115200
bootargs=console=ttyS0,115200 root=/dev/mtdblock4 rootfstype=squashfs ro init=/linuxrc LX_MEM=0x7f00000 mma_heap=mma_heap_name0,miu=0,sz=0x1500000 mma_memblock_remove=1 highres=off mmap_reserved=fb,miu=0,sz=0x300000,max_start_off=0x7C00000,max_end_off=0x7F00000
bootcmd=gpio output 85 1; bootlogo 0 0 0 0 0; mw 1f001cc0 11; gpio out 8 0; sf probe 0;sf read 0x22000000 ${sf_kernel_start} ${sf_kernel_size}; gpio out 8 1; sleepms 1000; gpio output 4 1; bootm 0x22000000
bootdelay=0
cpu_part_start=14270000
dispout=K101_IM2BVL
ethact=sstar_emac
ethaddr=00:30:1b:ba:02:db
filesize=1774c
miyoo_version=202303262339
sf_kernel_size=200000
sf_kernel_start=60000
sf_part_size=20000
sf_part_start=270000
stderr=serial
stdin=serial
stdout=serial
usb_folder=images
"#;
        assert_eq!(parse_firmware(data), "202303262339");
    }
}
